//! One pass over a read log: entries → record actions, applied to a state as they are
//! built, so every choice sees the table as it is. Where the log allows more than one table
//! (which copy, which print), the pass makes a **choice point** and takes the pick it's
//! given (an answer, or the search's decision); options that lead to the same table are
//! merged first, so they never become choices. A pick that turns out impossible later
//! (a fold error, or a clue such as a damage breakdown naming a Tool the Pokémon doesn't
//! have) ends the pass with a contradiction, and the search (`mod.rs`) tries another.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::cards::{Card, Cards, Kind};
use super::log::{Entry, Event, Log, OPPONENT, PlayDest, Spot, Sub, SubEvent, Used, YOU};
use super::table::{self, Fetch};
use crate::game::action::{Coin, ConditionKind, DeckPos, EndReason, Flag, Note};
use crate::game::fold::{apply_change, begin_action, face_down_now, finish_action};
use crate::game::record::{Contents, StartDeck, StartPlayer};
use crate::game::state::Pokemon;
use crate::game::{
    queries,
    Action, ActionKind, Change, ChangeKind, Id, Loc, NewCard, Player, Print, State, Viewer, Zone,
};

/// Where a choice is made: the log line (of the main entry) and which choice on that line.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceKey {
    pub line: usize,
    pub slot: u32,
}

/// One option of a choice: a card instance (which copy) or a print (which card).
/// `untagged`: JSON is just the number or the string.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum Pick {
    Instance(Id),
    Print(Print),
}

#[derive(Clone, Debug)]
pub struct Point {
    pub key: ChoiceKey,
    /// The node of the action being built.
    pub node: usize,
    pub prompt: String,
    pub options: Vec<Pick>,
    pub picked: usize,
    /// Settled by an answer: the search doesn't try the others.
    pub forced: bool,
    /// For an opponent's print (which card a name was): the name.
    pub opponent_print: Option<String>,
    /// Never asked, even when several options fit the log: they differ only in ways that
    /// don't matter (which of two Pokémon is marked as having used its Ability).
    pub quiet: bool,
}

/// Why a pass ended early.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    pub line: usize,
    pub text: String,
    pub message: String,
    /// No other picks can help (an unreadable line, a card missing from the decklist).
    pub hard: bool,
}

enum Failure {
    /// The picks so far can't be right.
    Contradiction(String),
    /// Nothing can fix this.
    Hard(String),
}

type R<T> = Result<T, Failure>;

fn contra<T>(message: impl Into<String>) -> R<T> {
    Err(Failure::Contradiction(message.into()))
}

pub struct Input<'a> {
    pub log: &'a Log,
    pub cards: &'a Cards,
    pub decklist: &'a Contents,
    /// Your prizes as far as you filled them in.
    pub prizes: &'a [Option<Print>],
    /// Where the prizes you filled in start in `prizes` (before: the ones the log shows you
    /// taking).
    pub filled_from: usize,
    pub answers: &'a BTreeMap<ChoiceKey, Pick>,
    /// The prints you said the opponent played, by name: their copies of that name are
    /// only ever these.
    pub played: &'a BTreeMap<String, Vec<Print>>,
}

pub struct Run {
    pub start: [StartPlayer; 2],
    pub actions: Vec<Action>,
    pub points: Vec<Point>,
    /// The pass hit a contradiction or a hard error.
    pub failed: Option<Stop>,
    /// Trainers played and Pokémon whose Abilities were used, by name.
    pub used: BTreeSet<String>,
    /// The prizes you took, in order (the log names them).
    pub taken: Vec<Print>,
}

pub fn run(input: &Input, decisions: &[usize]) -> Run {
    let mut search = Search::new(input);
    search.pass(decisions);
    search.run()
}

/// Passes over one input that share work: a pass picks up from the last pass's builder as it
/// was just before the first entry where this pass's picks differ (the search changes late
/// picks far more often than early ones), instead of reading the log from the start again.
/// A pass ends exactly as `run` from scratch would.
pub struct Search<'a> {
    start: [StartPlayer; 2],
    /// The last pass's builder, as it ended.
    last: Builder<'a>,
    failed: Option<Stop>,
    /// Builders saved just before an entry on the last pass's path, earliest first; the first
    /// is the start of the log.
    saved: Vec<Saved<'a>>,
    /// Entries where some pass made a choice: the ones worth saving before.
    choosy: Vec<bool>,
}

/// A builder saved before entry `entry`, without its append-only lists (actions, points, the
/// state's history): just their lengths, since the last pass's lists start the same way.
struct Saved<'a> {
    entry: usize,
    builder: Builder<'a>,
    actions: usize,
    points: usize,
    history: usize,
}

impl<'a> Search<'a> {
    pub fn new(input: &'a Input<'a>) -> Search<'a> {
        let total: u32 = input.decklist.iter().map(|(_, n)| n).sum();
        let start = [
            StartPlayer {
                deck: StartDeck {
                    count: total,
                    contents: Some(input.decklist.clone()),
                },
            },
            StartPlayer {
                deck: StartDeck {
                    count: 60,
                    contents: None,
                },
            },
        ];
        let state = State::new_game(&crate::game::record::Start {
            players: start.clone(),
        });
        let b = Builder {
            input,
            decisions: Vec::new(),
            state,
            actions: Vec::new(),
            points: Vec::new(),
            next_id: [1, 1001],
            cur: None,
            line: 0,
            slot: 0,
            coin_call: None,
            setup_reveals: BTreeMap::new(),
            turn_open: None,
            prizes_set: false,
            consumed: BTreeSet::new(),
            effect: None,
            healed: None,
            used: BTreeSet::new(),
            taken: Vec::new(),
            fresh: BTreeSet::new(),
            filled: BTreeSet::new(),
        };
        Search {
            start,
            saved: vec![Saved {
                entry: 0,
                builder: b.clone(),
                actions: 0,
                points: 0,
                history: 0,
            }],
            last: b,
            failed: None,
            choosy: vec![false; input.log.entries.len()],
        }
    }

    /// One pass with these decisions (see `Builder::choose`).
    pub fn pass(&mut self, decisions: &[usize]) {
        // The latest saved builder whose earlier choices all come out the same this time.
        let same = |m: usize, p: &Point| {
            p.forced || decisions.get(m).copied().unwrap_or(0).min(p.options.len() - 1) == p.picked
        };
        let mut from = 0;
        let mut m = 0;
        for (k, s) in self.saved.iter().enumerate().skip(1) {
            while m < s.points && same(m, &self.last.points[m]) {
                m += 1;
            }
            if m < s.points {
                break;
            }
            from = k;
        }
        self.saved.truncate(from + 1);
        let s = &self.saved[from];
        let mut b = s.builder.clone();
        b.actions = std::mem::take(&mut self.last.actions);
        b.actions.truncate(s.actions);
        b.points = std::mem::take(&mut self.last.points);
        b.points.truncate(s.points);
        b.state.history = std::mem::take(&mut self.last.state.history);
        b.state.history.truncate(s.history);
        b.decisions = decisions.to_vec();
        let mut i = s.entry;

        let entries = &b.input.log.entries;
        let mut failed = None;
        while i < entries.len() {
            if !b.consumed.contains(&i) {
                let first = i;
                if self.choosy[first] && self.saved.last().is_none_or(|s| s.entry != first) {
                    self.saved.push(b.save(first));
                }
                let before = b.points.len();
                b.line = entries[i].line;
                b.slot = 0;
                let done = b.entry(&mut i);
                if b.points.len() > before {
                    self.choosy[first] = true;
                }
                if let Err(f) = done {
                    let (message, hard) = match f {
                        Failure::Contradiction(m) => (m, false),
                        Failure::Hard(m) => (m, true),
                    };
                    let text = entries
                        .iter()
                        .find(|e| e.line == b.line)
                        .map(|e| e.text.clone())
                        .unwrap_or_default();
                    failed = Some(Stop {
                        line: b.line,
                        text,
                        message,
                        hard,
                    });
                    break;
                }
            }
            i += 1;
        }
        self.last = b;
        self.failed = failed;
    }

    /// The last pass's choice points.
    pub fn points(&self) -> &[Point] {
        &self.last.points
    }

    /// Why the last pass ended early, if it did.
    pub fn failed(&self) -> Option<&Stop> {
        self.failed.as_ref()
    }

    /// How many actions the last pass built.
    pub fn actions(&self) -> usize {
        self.last.actions.len()
    }

    /// The last pass as a `Run`.
    pub fn run(&self) -> Run {
        Run {
            start: self.start.clone(),
            actions: self.last.actions.clone(),
            points: self.last.points.clone(),
            failed: self.failed.clone(),
            used: self.last.used.clone(),
            taken: self.last.taken.clone(),
        }
    }
}

#[derive(Clone)]
struct Builder<'a> {
    input: &'a Input<'a>,
    decisions: Vec<usize>,
    state: State,
    actions: Vec<Action>,
    points: Vec<Point>,
    next_id: [Id; 2],
    cur: Option<Action>,
    line: usize,
    slot: u32,
    coin_call: Option<(Player, Coin)>,
    /// The opponent's face-down setup Pokémon, revealed by `revealStart`.
    setup_reveals: BTreeMap<Id, Print>,
    /// Whose turn is running and hasn't logged its end.
    turn_open: Option<Player>,
    prizes_set: bool,
    /// Entries already handled by an earlier entry (a retreat's new Active, prize cards…).
    consumed: BTreeSet<usize>,
    /// The card (and Ability or attack) whose effect the current sub-entries belong to.
    effect: Option<(Card, Option<String>)>,
    /// The Pokémon the current effect healed: where its "moved … to their hand" cards come
    /// from (Wally's Compassion).
    healed: Option<Id>,
    used: BTreeSet<String>,
    taken: Vec<Print>,
    /// Pokémon (by bottom card) put into play or evolved this turn: they can't evolve.
    fresh: BTreeSet<Id>,
    /// Your prizes as you filled them in (not the ones known from being taken).
    filled: BTreeSet<Id>,
}

fn player_name(p: Player) -> &'static str {
    if p == YOU { "You" } else { "Opponent" }
}

fn hand(p: Player) -> Loc {
    Loc {
        zone: Zone::Hand,
        player: Some(p),
    }
}

fn to(zone: Zone) -> Loc {
    Loc { zone, player: None }
}

fn condition_kind(name: &str) -> Option<ConditionKind> {
    Some(match name {
        "Asleep" => ConditionKind::Asleep,
        "Confused" => ConditionKind::Confused,
        "Paralyzed" => ConditionKind::Paralyzed,
        "Poisoned" => ConditionKind::Poisoned,
        "Burned" => ConditionKind::Burned,
        _ => return None,
    })
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

impl<'a> Builder<'a> {
    /// A copy for `Search`, saved before entry `entry`, without the append-only lists.
    fn save(&mut self, entry: usize) -> Saved<'a> {
        let actions = std::mem::take(&mut self.actions);
        let points = std::mem::take(&mut self.points);
        let history = std::mem::take(&mut self.state.history);
        let saved = Saved {
            entry,
            builder: self.clone(),
            actions: actions.len(),
            points: points.len(),
            history: history.len(),
        };
        self.actions = actions;
        self.points = points;
        self.state.history = history;
        saved
    }

    // ---- the action being built -------------------------------------------------------

    fn begin(&mut self, kind: ActionKind, inferred: bool) -> R<()> {
        let action = Action {
            kind,
            changes: Vec::new(),
            note: Note {
                flag: inferred.then_some(Flag::Inferred),
            },
        };
        begin_action(&mut self.state, self.actions.len(), &action)
            .map_err(|e| Failure::Contradiction(e.message))?;
        self.cur = Some(action);
        self.healed = None;
        Ok(())
    }

    fn change(&mut self, kind: ChangeKind) -> R<()> {
        self.change_flagged(kind, false)
    }

    fn change_flagged(&mut self, kind: ChangeKind, inferred: bool) -> R<()> {
        let change = Change {
            kind,
            note: Note {
                flag: inferred.then_some(Flag::Inferred),
            },
        };
        let face_down = face_down_now(&self.state);
        apply_change(&mut self.state, &change, face_down).map_err(Failure::Contradiction)?;
        self.cur.as_mut().expect("an action is open").changes.push(change);
        Ok(())
    }

    fn end(&mut self) -> R<()> {
        let action = self.cur.take().expect("an action is open");
        finish_action(&mut self.state, self.actions.len(), &action)
            .map_err(|e| Failure::Contradiction(e.message))?;
        self.actions.push(action);
        self.effect = None;
        Ok(())
    }

    fn new_id(&mut self, p: Player) -> Id {
        let id = self.next_id[p as usize];
        self.next_id[p as usize] += 1;
        id
    }

    // ---- card lookups -----------------------------------------------------------------

    fn card(&self, id: Id) -> Option<&'a Card> {
        self.input.cards.of_print(self.state.print_of(id)?)
    }

    fn name_of(&self, id: Id) -> Option<&'a str> {
        self.card(id).map(|c| c.name.as_str())
    }

    /// Any card with this name (for its kind before an opponent's card is revealed).
    fn card_named(&self, name: &str) -> R<&'a Card> {
        self.input
            .cards
            .named(name)
            .into_iter()
            .next()
            .ok_or_else(|| Failure::Hard(format!("no card called {name} in the card data")))
    }

    fn pokemon(&self, p: Player) -> impl Iterator<Item = (Spot, &Pokemon)> {
        let ps = &self.state.players[p as usize];
        ps.active
            .iter()
            .map(|a| (Spot::Active, a))
            .chain(ps.bench.iter().map(|b| (Spot::Bench, b)))
    }

    fn pokemon_of(&self, bottom: Id) -> Option<&Pokemon> {
        (0..2)
            .flat_map(|p| self.pokemon(p))
            .map(|(_, pk)| pk)
            .find(|pk| pk.stack.first() == Some(&bottom))
    }

    fn top_name(&self, pk: &Pokemon) -> Option<&'a str> {
        self.name_of(*pk.stack.last()?)
    }

    /// The card's game text identity (reprints with the same text share it).
    fn text_id(&self, id: Id) -> Option<String> {
        self.card(id)
            .map(|c| c.id.clone())
            .or_else(|| self.state.print_of(id).map(String::from))
    }

    /// Two instances with the same signature lead to the same table, so choosing between
    /// them is no choice: same card, and for a Pokémon in play the same stack, attachments,
    /// damage and conditions.
    fn signature(&self, id: Id) -> String {
        match self.pokemon_of(id) {
            Some(pk) => {
                let stack: Vec<_> = pk.stack.iter().map(|&c| self.text_id(c)).collect();
                let mut attached: Vec<_> = pk.attached.iter().map(|&c| self.text_id(c)).collect();
                attached.sort();
                format!("{stack:?}|{attached:?}|{}|{:?}", pk.counters, pk.conditions)
            }
            None => format!("{:?}", self.text_id(id)),
        }
    }

    /// Whether a card in play (either side's Pokémon, their attachments, the Stadium) has
    /// text about `what`, so it could have changed a clue about it: then the clue proves
    /// nothing. `what` is lowercase; `ignore` lists phrases that mention it without changing
    /// it.
    fn could_change(&self, what: &'static str, ignore: &'static [&'static str]) -> bool {
        let in_play = (0..2)
            .flat_map(|p| self.pokemon(p))
            .flat_map(|(_, pk)| pk.stack.last().into_iter().chain(&pk.attached))
            .chain(&self.state.stadium);
        in_play
            .filter_map(|&id| self.card(id))
            .any(|c| self.input.cards.mentions(c, what, ignore))
    }

    /// Weakness and Resistance texts that only say when an effect applies.
    const WR_TIMING: &'static [&'static str] = &[
        "before applying weakness and resistance",
        "after applying weakness and resistance",
    ];

    // ---- choices ------------------------------------------------------------------------

    fn choose(&mut self, prompt: String, options: Vec<Pick>) -> usize {
        self.choose_as(prompt, options, None)
    }

    fn choose_as(&mut self, prompt: String, options: Vec<Pick>, opponent_print: Option<&str>) -> usize {
        self.choose_point(prompt, options, opponent_print, false)
    }

    fn choose_point(
        &mut self,
        prompt: String,
        options: Vec<Pick>,
        opponent_print: Option<&str>,
        quiet: bool,
    ) -> usize {
        if options.len() <= 1 {
            return 0;
        }
        let key = ChoiceKey {
            line: self.line,
            slot: self.slot,
        };
        self.slot += 1;
        let answered = self
            .input
            .answers
            .get(&key)
            .and_then(|a| options.iter().position(|o| o == a));
        let picked = match answered {
            Some(i) => i,
            None => self
                .decisions
                .get(self.points.len())
                .copied()
                .unwrap_or(0)
                .min(options.len() - 1),
        };
        self.points.push(Point {
            key,
            node: self.actions.len(),
            prompt,
            options,
            picked,
            forced: answered.is_some(),
            opponent_print: opponent_print.map(str::to_string),
            quiet,
        });
        picked
    }

    fn choose_instance(&mut self, ids: Vec<Id>, prompt: String) -> Id {
        let mut seen = BTreeSet::new();
        let distinct: Vec<Id> = ids
            .into_iter()
            .filter(|&id| seen.insert(self.signature(id)))
            .collect();
        let options = distinct.iter().map(|&id| Pick::Instance(id)).collect();
        distinct[self.choose(prompt, options)]
    }

    /// A limit on the player ("You can't use more than 1 Lunar Cycle Ability each turn";
    /// "… more than 1 Ability that has "Last-Ditch" in its name …"): a contradiction when
    /// `p` already used an Ability it covers this turn.
    fn check_ability_limit(&self, p: Player, ability: &str) -> R<()> {
        let text = self
            .pokemon(p)
            .filter_map(|(_, pk)| pk.stack.last().and_then(|&top| self.card(top)))
            .flat_map(|c| &c.abilities)
            .find(|a| a.name == ability)
            .map(|a| a.text.as_str())
            .unwrap_or_default();
        let Some(rest) = text.split("can't use more than 1 ").nth(1) else {
            return Ok(());
        };
        let covers = |name: &str| match rest.strip_prefix("Ability that has \"") {
            Some(r) => r.split('"').next().is_some_and(|part| name.contains(part)),
            None => rest.starts_with(&format!("{name} Ability")),
        };
        let used = queries::ability_uses_this_turn(&self.state)
            .into_iter()
            .filter(|&(who, _)| who == p)
            .filter_map(|(_, user)| self.card(user))
            .flat_map(|c| &c.abilities)
            .any(|a| covers(&a.name));
        if used && covers(ability) {
            return contra(format!(
                "{} can't use more than 1 {ability} Ability each turn",
                player_name(p)
            ));
        }
        Ok(())
    }

    /// Which of `p`'s Pokémon named `name` used its Ability `ability` (the Active first).
    /// Once a turn, not one that already used it this turn. When the Ability's text never
    /// says "this Pokémon", which one used it changes nothing but which is marked as used,
    /// so it isn't asked: the search keeps any that fits the log (a later use by a second
    /// copy, or the first one leaving play, settles it).
    fn pick_ability_user(&mut self, p: Player, name: &str, ability: &str) -> R<Id> {
        self.check_ability_limit(p, ability)?;
        let used = queries::abilities_used_this_turn(&self.state);
        let mut ids = Vec::new();
        let mut matters = false;
        for (_, pk) in self.pokemon(p) {
            if self.top_name(pk) != Some(name) {
                continue;
            }
            let Some(a) = pk
                .stack
                .last()
                .and_then(|&top| self.card(top))
                .and_then(|c| c.abilities.iter().find(|a| a.name == ability))
            else {
                continue;
            };
            let text = a.text.to_lowercase();
            if text.contains("once during your turn") && used.contains(&pk.stack[0]) {
                continue;
            }
            matters |= text.contains("this pokémon");
            ids.push(pk.stack[0]);
        }
        if ids.is_empty() {
            return contra(format!(
                "{} had no {name} in play that could use {ability}",
                player_name(p)
            ));
        }
        let prompt = format!("Which {name} used {ability}?");
        if matters {
            return Ok(self.choose_instance(ids, prompt));
        }
        let options = ids.iter().map(|&id| Pick::Instance(id)).collect();
        Ok(ids[self.choose_point(prompt, options, None, true)])
    }

    /// The print of a card named in the log. Yours come from your decklist, limited by the
    /// copies not already accounted for; the opponent's from the card data.
    fn print_for(&mut self, p: Player, name: &str) -> R<Print> {
        self.print_in_batch(p, name, &[])
    }

    /// The same, for one of several cards that arrive together (a draw of 8): `batch` holds
    /// the prints already picked for the others. They count against your list, and copies of
    /// one name take their prints in a fixed order, since the order within a batch changes
    /// nothing (two Riolu of different prints drawn together is one table, not two).
    fn print_in_batch(&mut self, p: Player, name: &str, batch: &[Print]) -> R<Print> {
        if p == OPPONENT {
            let mut cards = self.input.cards.named(name);
            if cards.is_empty() {
                return Err(Failure::Hard(format!("no card called {name} in the card data")));
            }
            let from = batch
                .iter()
                .filter_map(|b| cards.iter().position(|c| c.id == *b))
                .max()
                .unwrap_or(0);
            cards.drain(..from);
            if let Some(played) = self.input.played.get(name) {
                let all = cards.len();
                cards.retain(|c| played.contains(&c.id));
                if cards.is_empty() {
                    return contra(format!("none of the {name} prints you picked fits here"));
                }
                // Keep the slot a choice would have taken, so the keys of later choices on
                // this line don't depend on the prints picked.
                if cards.len() == 1 && all > 1 {
                    self.slot += 1;
                }
            }
            let options: Vec<Pick> = cards.iter().map(|c| Pick::Print(c.id.clone())).collect();
            let i = self.choose_as(format!("Which {name} was it?"), options, Some(name));
            return Ok(cards[i].id.clone());
        }
        // Your list's prints of this name, grouped by game text.
        let mut groups: Vec<(String, Vec<(Print, u32)>)> = Vec::new();
        for (print, count) in self.input.decklist {
            let Some(card) = self.input.cards.of_print(print) else {
                continue;
            };
            if card.name != name {
                continue;
            }
            match groups.iter_mut().find(|(id, _)| *id == card.id) {
                Some((_, g)) => g.push((print.clone(), *count)),
                None => groups.push((card.id.clone(), vec![(print.clone(), *count)])),
            }
        }
        if groups.is_empty() {
            return Err(Failure::Hard(format!(
                "Your log shows {name}, but your decklist has none"
            )));
        }
        // Copies of each of these prints already known, in one look over the table.
        let mut in_state: Vec<(&str, usize)> = groups
            .iter()
            .flat_map(|(_, g)| g.iter().map(|(p, _)| (p.as_str(), 0)))
            .collect();
        for c in self.state.cards.values() {
            if c.owner == YOU
                && let Some(print) = c.card.as_deref()
                && let Some(n) = in_state.iter_mut().find(|(p, _)| *p == print)
            {
                n.1 += 1;
            }
        }
        let known = |print: &str| {
            let in_batch = batch.iter().filter(|b| *b == print).count();
            let seen = in_state.iter().find(|(p, _)| *p == print).map_or(0, |(_, n)| *n);
            (seen + in_batch) as u32
        };
        let from = batch
            .iter()
            .filter_map(|b| groups.iter().position(|(_, g)| g.iter().any(|(pr, _)| pr == b)))
            .max()
            .unwrap_or(0);
        let options: Vec<Print> = groups[from..]
            .iter()
            .filter_map(|(_, g)| {
                g.iter()
                    .find(|(print, count)| known(print) < *count)
                    .map(|(print, _)| print.clone())
            })
            .collect();
        if options.is_empty() {
            let listed: u32 = groups.iter().flat_map(|(_, g)| g.iter().map(|(_, n)| n)).sum();
            let seen = self
                .state
                .cards
                .values()
                .filter(|c| {
                    c.owner == YOU
                        && c.card
                            .as_deref()
                            .and_then(|pr| self.input.cards.of_print(pr))
                            .is_some_and(|c| c.name == name)
                })
                .count();
            return contra(format!(
                "Your log shows {} {name} at once, but your decklist has {listed}",
                seen + 1
            ));
        }
        let picks = options.iter().map(|p| Pick::Print(p.clone())).collect();
        let i = self.choose(format!("Which {name} was it?"), picks);
        Ok(options[i].clone())
    }

    /// A card from the hand by name: a known copy, or (for the opponent) one of their unknown
    /// cards, with the print it's revealed as.
    fn hand_pick(&mut self, p: Player, name: &str, prompt: String) -> R<(Id, Option<Print>)> {
        let hand = self.state.players[p as usize].hand.clone();
        let known: Vec<Id> = hand
            .iter()
            .copied()
            .filter(|&id| self.name_of(id) == Some(name))
            .collect();
        if !known.is_empty() {
            return Ok((self.choose_instance(known, prompt), None));
        }
        if p == OPPONENT
            && let Some(&id) = hand.iter().find(|&&id| self.state.print_of(id).is_none())
        {
            let print = self.print_for(p, name)?;
            return Ok((id, Some(print)));
        }
        contra(format!("{} had no {name} in hand", player_name(p)))
    }

    fn reveal(&mut self, id: Id, print: Option<Print>) -> R<()> {
        match print {
            Some(print) => self.change(ChangeKind::Reveal {
                cards: BTreeMap::from([(id, print)]),
                to: Viewer::All,
            }),
            None => Ok(()),
        }
    }

    /// A Pokémon in play by name (its bottom card), in `spot` or anywhere.
    fn pick_pokemon(&mut self, p: Player, name: &str, spot: Option<Spot>, prompt: String) -> R<Id> {
        self.pick_pokemon_where(p, name, spot, prompt, |_, _| true, "")
    }

    /// The same, among those that pass `legal` (a clue); `why` says why the others can't be
    /// it, for the contradiction when none passes.
    fn pick_pokemon_where(
        &mut self,
        p: Player,
        name: &str,
        spot: Option<Spot>,
        prompt: String,
        legal: impl Fn(&Self, &Pokemon) -> bool,
        why: &str,
    ) -> R<Id> {
        let named: Vec<&Pokemon> = self
            .pokemon(p)
            .filter(|(s, pk)| spot.is_none_or(|w| w == *s) && self.top_name(pk) == Some(name))
            .map(|(_, pk)| pk)
            .collect();
        if named.is_empty() {
            let place = match spot {
                Some(Spot::Active) => " in the Active Spot",
                Some(Spot::Bench) => " on the Bench",
                None => " in play",
            };
            return contra(format!("{} had no {name}{place}", player_name(p)));
        }
        let ids: Vec<Id> = named
            .into_iter()
            .filter(|pk| legal(self, pk))
            .map(|pk| pk.stack[0])
            .collect();
        if ids.is_empty() {
            return contra(format!("{}'s {name} {why}", player_name(p)));
        }
        Ok(self.choose_instance(ids, prompt))
    }

    /// The Active Pokémon if it has this name, else one on the Bench.
    fn pick_pokemon_active_first(&mut self, p: Player, name: &str, prompt: String) -> R<Id> {
        if let Some(a) = &self.state.players[p as usize].active
            && self.top_name(a) == Some(name)
        {
            return Ok(a.stack[0]);
        }
        self.pick_pokemon(p, name, Some(Spot::Bench), prompt)
    }

    fn active_named(&self, p: Player, name: &str) -> Option<Id> {
        let a = self.state.players[p as usize].active.as_ref()?;
        (self.top_name(a) == Some(name)).then(|| a.stack[0])
    }

    fn new_cards(&mut self, p: Player, names: &[String], count: u32) -> R<Vec<NewCard>> {
        if names.is_empty() {
            return Ok((0..count)
                .map(|_| NewCard {
                    id: self.new_id(p),
                    card: None,
                })
                .collect());
        }
        let mut cards = Vec::new();
        let mut batch: BTreeMap<&str, Vec<Print>> = BTreeMap::new();
        for name in names {
            let same = batch.entry(name).or_default();
            let print = self.print_in_batch(p, name, &same.clone())?;
            batch.get_mut(name.as_str()).expect("entered").push(print.clone());
            cards.push(NewCard {
                id: self.new_id(p),
                card: Some(print),
            });
        }
        Ok(cards)
    }

    // ---- entries ------------------------------------------------------------------------

    fn entries(&self) -> &'a [Entry] {
        &self.input.log.entries
    }

    /// The next entry if it hasn't been handled, for entries that continue this one.
    fn next_if(&mut self, i: usize, test: impl Fn(&Event) -> bool) -> Option<&'a Entry> {
        let j = (i + 1..self.entries().len()).find(|j| !self.consumed.contains(j))?;
        let e = &self.entries()[j];
        if test(&e.event) {
            self.consumed.insert(j);
            // Choices and errors from here on belong to that line.
            self.line = e.line;
            self.slot = 0;
            Some(e)
        } else {
            None
        }
    }

    fn entry(&mut self, i: &mut usize) -> R<()> {
        let e = &self.entries()[*i];
        match &e.event {
            Event::CoinCall { who, heads } => {
                self.coin_call = Some((*who, if *heads { Coin::Heads } else { Coin::Tails }));
                Ok(())
            }
            Event::CoinWon { who } => {
                let (caller, call) = self
                    .coin_call
                    .ok_or_else(|| Failure::Hard("the coin flip's call isn't in the log".into()))?;
                self.begin(
                    ActionKind::OpeningCoinFlip {
                        caller,
                        call,
                        winner: *who,
                    },
                    false,
                )?;
                self.end()
            }
            Event::GoFirst { who, first } => {
                let first = if *first { *who } else { 1 - *who };
                self.begin(ActionKind::ChooseFirst { player: *who, first }, false)?;
                self.end()
            }
            Event::OpeningHand { who } => self.opening(*i, *who),
            Event::Mulligan { .. } => Err(Failure::Hard("a mulligan with no opening hand before it".into())),
            Event::MulliganBonus { who, count } => {
                self.begin(
                    ActionKind::MulliganDraws {
                        player: *who,
                        count: *count,
                    },
                    false,
                )?;
                for sub in &e.subs {
                    match &sub.event {
                        SubEvent::Drew { who: w, card, count } if w == who => {
                            let names = card.clone().map(|c| vec![c]).unwrap_or_else(|| sub.names());
                            let cards = self.new_cards(*who, &names, *count)?;
                            self.change(ChangeKind::Draw { player: *who, cards })?;
                        }
                        _ => {
                            return Err(Failure::Hard(
                                "the importer can't read this mulligan draw yet".into(),
                            ));
                        }
                    }
                }
                self.end()
            }
            Event::PlayTo { who, card, to } if self.state.turn == 0 => self.place_start(*who, card, *to),
            Event::TurnStart { who } => self.turn_start(*i, *who),
            Event::Checkup => self.checkup(*i),
            Event::Drew { .. } => Err(Failure::Hard("a draw that doesn't start a turn".into())),
            Event::PlayTo {
                who,
                card,
                to: PlayDest::Bench,
            } => {
                let (id, print) = self.hand_pick(*who, card, format!("Which {card} went to the Bench?"))?;
                self.begin(
                    ActionKind::PlayBasic {
                        player: *who,
                        card: id,
                    },
                    false,
                )?;
                self.reveal(id, print)?;
                self.change(ChangeKind::Move {
                    cards: vec![id],
                    to: to(Zone::Bench),
                })?;
                self.fresh.insert(id);
                self.end()
            }
            Event::PlayTo {
                who,
                card,
                to: PlayDest::Stadium,
            } => self.play_stadium(e, *who, card),
            Event::PlayTo {
                to: PlayDest::Active, ..
            } => Err(Failure::Hard(
                "a card played to the Active Spot after setup".into(),
            )),
            Event::Play { who, card } => self.play(e, *who, card),
            Event::Attach {
                who,
                card,
                onto,
                spot,
            } => {
                let data = self.card_named(card)?;
                // A Pokémon holds one Tool, unless something in play allows more.
                let one_tool = data.is_tool() && !self.could_change("pokémon tools", &[]);
                let target = self.pick_pokemon_where(
                    *who,
                    onto,
                    Some(*spot),
                    format!("Which {onto} got the {card}?"),
                    |b, pk| !one_tool || !pk.attached.iter().any(|&a| b.card(a).is_some_and(Card::is_tool)),
                    "already had a Pokémon Tool",
                )?;
                let (id, print) = self.hand_pick(*who, card, format!("Which {card} was attached?"))?;
                let kind = if data.kind == Kind::Energy {
                    ActionKind::AttachEnergy {
                        player: *who,
                        card: id,
                        onto: target,
                    }
                } else {
                    self.used.insert(card.clone());
                    ActionKind::PlayCard {
                        player: *who,
                        card: id,
                    }
                };
                self.begin(kind, false)?;
                self.reveal(id, print)?;
                self.change(ChangeKind::Move {
                    cards: vec![id],
                    to: to(Zone::Attached { on: target }),
                })?;
                self.end()
            }
            Event::Evolve {
                who,
                from,
                to: into,
                spot,
            } => {
                // A Pokémon put into play or evolved this turn can't evolve, unless something
                // in play lets it.
                let rule = !self.could_change("evolve", &[]);
                let target = self.pick_pokemon_where(
                    *who,
                    from,
                    Some(*spot),
                    format!("Which {from} evolved into {into}?"),
                    |b, pk| !rule || !b.fresh.contains(&pk.stack[0]),
                    "had all been put into play this turn",
                )?;
                let (id, print) = self.hand_pick(*who, into, format!("Which {into} was it?"))?;
                self.begin(
                    ActionKind::Evolve {
                        player: *who,
                        card: id,
                        onto: target,
                    },
                    false,
                )?;
                self.reveal(id, print)?;
                self.change(ChangeKind::Move {
                    cards: vec![id],
                    to: to(Zone::Stack { on: target }),
                })?;
                self.fresh.insert(target);
                self.end()
            }
            Event::Retreat { who, card } => self.retreat(*i, e, *who, card),
            Event::NowActive { who, card } => {
                if self.active_named(*who, card).is_some() {
                    return Ok(()); // already there: a switch in the line before said so
                }
                if self.state.players[*who as usize].active.is_some() {
                    return contra(format!(
                        "{card} can't be the new Active: the Active Spot isn't empty"
                    ));
                }
                let id = self.pick_pokemon(
                    *who,
                    card,
                    Some(Spot::Bench),
                    format!("Which {card} became the Active Pokémon?"),
                )?;
                self.begin(
                    ActionKind::Promote {
                        player: *who,
                        pokemon: id,
                    },
                    false,
                )?;
                self.change(ChangeKind::Move {
                    cards: vec![id],
                    to: to(Zone::Active),
                })?;
                self.end()
            }
            Event::Used(u) => self.used_line(u, &e.subs),
            Event::EndTurn { who } => {
                self.turn_open = None;
                self.begin(ActionKind::EndTurn { player: *who }, false)?;
                self.end()
            }
            Event::KnockedOut { who, card } => self.knock_out(*i, e, *who, card),
            Event::TookPrizes { who, count } => self.take_prizes(*i, *who, *count),
            Event::DiscardedFrom { .. } | Event::AddedToHand { .. } | Event::Counters { .. } => {
                Err(Failure::Hard("the importer can't place this line yet".into()))
            }
            Event::Activated { card } => {
                let Some(&id) = self
                    .state
                    .stadium
                    .iter()
                    .find(|&&id| self.name_of(id) == Some(card.as_str()))
                else {
                    return contra(format!("{card} isn't in play"));
                };
                let owner = self.state.cards[&id].owner;
                self.used.insert(card.clone());
                self.begin(
                    ActionKind::Trigger {
                        player: owner,
                        card: id,
                    },
                    false,
                )?;
                for sub in &e.subs {
                    self.effect_sub(sub)?;
                }
                self.end()
            }
            Event::Conceded { who } => {
                self.begin(
                    ActionKind::EndGame {
                        winner: Some(1 - *who),
                        reason: EndReason::Concede,
                    },
                    false,
                )?;
                self.end()
            }
        }
    }

    /// The opening hand and the player's mulligans. Live logs the hand they keep first,
    /// then each mulligan with the hand they showed.
    fn opening(&mut self, i: usize, who: Player) -> R<()> {
        let e = &self.entries()[i];
        let kept: Option<Vec<String>> = (who == YOU).then(|| e.subs.iter().flat_map(|s| s.names()).collect());
        let mut shown: Vec<(usize, Vec<String>)> = Vec::new();
        for (j, m) in self.entries().iter().enumerate().skip(i + 1) {
            match &m.event {
                Event::TurnStart { .. } => break,
                Event::Mulligan { who: w } if *w == who => {
                    self.consumed.insert(j);
                    shown.push((m.line, m.subs.iter().flat_map(|s| s.names()).collect()));
                }
                _ => {}
            }
        }
        let mut hands: Vec<Option<Vec<String>>> = shown.iter().map(|(_, h)| Some(h.clone())).collect();
        hands.push(kept);
        self.begin(ActionKind::OpeningHand { player: who }, false)?;
        let first = if who == YOU {
            hands[0].clone().unwrap_or_default()
        } else {
            Vec::new()
        };
        let cards = self.new_cards(who, &first, 7)?;
        self.change(ChangeKind::Draw { player: who, cards })?;
        self.end()?;
        for (k, (line, names)) in shown.iter().enumerate() {
            self.line = *line;
            self.slot = 0;
            self.begin(ActionKind::Mulligan { player: who }, false)?;
            let hand = self.state.players[who as usize].hand.clone();
            if hand.len() != names.len() {
                return contra(format!(
                    "the mulligan shows {} cards, but the hand had {}",
                    names.len(),
                    hand.len()
                ));
            }
            let mut revealed = BTreeMap::new();
            let mut batch: BTreeMap<&str, Vec<Print>> = BTreeMap::new();
            for (&id, name) in hand.iter().zip(names) {
                let print = match self.state.print_of(id) {
                    Some(p) => p.to_string(),
                    None => {
                        let same = batch.get(name.as_str()).cloned().unwrap_or_default();
                        self.print_in_batch(who, name, &same)?
                    }
                };
                batch.entry(name).or_default().push(print.clone());
                revealed.insert(id, print);
            }
            self.change(ChangeKind::Reveal {
                cards: revealed,
                to: Viewer::All,
            })?;
            self.change(ChangeKind::ToDeck {
                cards: hand,
                pos: DeckPos::Pool,
            })?;
            self.change(ChangeKind::Shuffle { player: who })?;
            let next = if who == YOU {
                hands[k + 1].clone().unwrap_or_default()
            } else {
                Vec::new()
            };
            let cards = self.new_cards(who, &next, 7)?;
            self.change(ChangeKind::Draw { player: who, cards })?;
            self.end()?;
        }
        Ok(())
    }

    fn place_start(&mut self, who: Player, card: &str, to_: PlayDest) -> R<()> {
        let zone = match to_ {
            PlayDest::Active => Zone::Active,
            PlayDest::Bench => Zone::Bench,
            PlayDest::Stadium => return Err(Failure::Hard("a Stadium played during setup".into())),
        };
        let (id, print) = self.hand_pick(who, card, format!("Which {card} did you start with?"))?;
        if let Some(print) = print {
            self.setup_reveals.insert(id, print);
        }
        self.begin(ActionKind::PlaceStart { player: who }, false)?;
        self.change(ChangeKind::Move {
            cards: vec![id],
            to: to(zone),
        })?;
        self.end()
    }

    fn close_turn(&mut self) -> R<()> {
        if let Some(p) = self.turn_open.take() {
            self.begin(ActionKind::EndTurn { player: p }, true)?;
            self.end()?;
        }
        Ok(())
    }

    fn turn_start(&mut self, i: usize, who: Player) -> R<()> {
        self.close_turn()?;
        if !self.prizes_set {
            self.prizes_set = true;
            for p in [YOU, OPPONENT] {
                self.begin(ActionKind::SetPrizes { player: p }, true)?;
                let cards: Vec<NewCard> = (0..6)
                    .map(|k| NewCard {
                        id: self.new_id(p),
                        card: if p == YOU {
                            self.input.prizes.get(k).cloned().flatten()
                        } else {
                            None
                        },
                    })
                    .collect();
                if p == YOU {
                    self.filled.extend(
                        cards
                            .iter()
                            .enumerate()
                            .filter(|(k, c)| *k >= self.input.filled_from && c.card.is_some())
                            .map(|(_, c)| c.id),
                    );
                }
                self.change(ChangeKind::FromDeck {
                    player: p,
                    cards,
                    to: to(Zone::Prizes),
                    seen: None,
                })?;
                self.end()?;
            }
            self.begin(ActionKind::RevealStart, false)?;
            if !self.setup_reveals.is_empty() {
                let cards = std::mem::take(&mut self.setup_reveals);
                self.change(ChangeKind::Reveal {
                    cards,
                    to: Viewer::All,
                })?;
            }
            self.end()?;
        }
        self.fresh.clear();
        self.begin(ActionKind::StartTurn { player: who }, false)?;
        if let Some(d) = self.next_if(i, |ev| matches!(ev, Event::Drew { who: w, .. } if *w == who)) {
            let Event::Drew { card, .. } = &d.event else {
                unreachable!()
            };
            let names: Vec<String> = card.iter().cloned().collect();
            let cards = self.new_cards(who, &names, 1)?;
            self.change(ChangeKind::Draw { player: who, cards })?;
        }
        self.turn_open = Some(who);
        self.end()
    }

    fn checkup(&mut self, i: usize) -> R<()> {
        self.close_turn()?;
        self.begin(ActionKind::Checkup, false)?;
        while let Some(c) = self.next_if(i, |ev| matches!(ev, Event::Counters { .. })) {
            let Event::Counters { count, who, pokemon } = &c.event else {
                unreachable!()
            };
            let id = self.pick_pokemon_active_first(
                *who,
                pokemon,
                format!("Which {pokemon} got the damage counters?"),
            )?;
            self.change(ChangeKind::Counters {
                pokemon: id,
                count: *count,
            })?;
        }
        self.end()
    }

    fn play_stadium(&mut self, e: &Entry, who: Player, card: &str) -> R<()> {
        let (id, print) = self.hand_pick(who, card, format!("Which {card} was played?"))?;
        self.used.insert(card.to_string());
        let old: Vec<Id> = self.state.stadium.clone();
        self.begin(
            ActionKind::PlayCard {
                player: who,
                card: id,
            },
            false,
        )?;
        self.reveal(id, print)?;
        self.change(ChangeKind::Move {
            cards: vec![id],
            to: to(Zone::Stadium),
        })?;
        for sub in &e.subs {
            match &sub.event {
                SubEvent::Discarded { card: Some(name), .. }
                    if old.iter().any(|&o| self.name_of(o) == Some(name.as_str())) =>
                {
                    let o = *old
                        .iter()
                        .find(|&&o| self.name_of(o) == Some(name.as_str()))
                        .expect("checked");
                    self.change(ChangeKind::Move {
                        cards: vec![o],
                        to: to(Zone::Discard),
                    })?;
                }
                _ => self.effect_sub(sub)?,
            }
        }
        self.end()
    }

    fn play(&mut self, e: &Entry, who: Player, card: &str) -> R<()> {
        let data = self.card_named(card)?;
        if data.kind == Kind::Pokemon {
            // Live words some Ability uses as playing the card ("played Dudunsparce").
            let ability = data.abilities.first().map(|a| a.name.clone());
            let id = match &ability {
                Some(a) => self.pick_ability_user(who, card, a)?,
                None => self.pick_pokemon(who, card, None, format!("Which {card} used its Ability?"))?,
            };
            let top = self
                .pokemon_of(id)
                .and_then(|pk| pk.stack.last().copied())
                .expect("in play");
            let data = self.card(top).expect("in play, so known");
            self.used.insert(card.to_string());
            self.begin(
                ActionKind::UseAbility {
                    player: who,
                    pokemon: id,
                },
                false,
            )?;
            self.effect = Some((data.clone(), ability));
            for sub in &e.subs {
                self.effect_sub(sub)?;
            }
            return self.end();
        }
        let (id, print) = self.hand_pick(who, card, format!("Which {card} was played?"))?;
        self.used.insert(card.to_string());
        self.begin(
            ActionKind::PlayCard {
                player: who,
                card: id,
            },
            false,
        )?;
        self.reveal(id, print)?;
        self.change(ChangeKind::Move {
            cards: vec![id],
            to: to(Zone::Pending),
        })?;
        self.effect = Some((self.card(id).expect("known now").clone(), None));
        for sub in &e.subs {
            self.effect_sub(sub)?;
        }
        self.change(ChangeKind::Move {
            cards: vec![id],
            to: to(Zone::Discard),
        })?;
        self.end()
    }

    fn retreat(&mut self, i: usize, e: &Entry, who: Player, card: &str) -> R<()> {
        let Some(from) = self.active_named(who, card) else {
            return contra(format!("{card} wasn't the Active Pokémon"));
        };
        let Some(next) = self.next_if(i, |ev| matches!(ev, Event::NowActive { who: w, .. } if *w == who))
        else {
            return Err(Failure::Hard(
                "a retreat with no new Active Pokémon after it".into(),
            ));
        };
        let Event::NowActive { card: new, .. } = &next.event else {
            unreachable!()
        };
        let target = self.pick_pokemon(
            who,
            new,
            Some(Spot::Bench),
            format!("Which {new} became the Active Pokémon?"),
        )?;
        self.begin(
            ActionKind::Retreat {
                player: who,
                pokemon: from,
                to: target,
            },
            false,
        )?;
        // The Retreat Cost: as many Energy as the card says, unless something in play could
        // change it, or a discarded Energy could provide more than one.
        let discards: Vec<&String> = e
            .subs
            .iter()
            .filter_map(|s| match &s.event {
                SubEvent::Discarded { card: Some(name), .. } => Some(name),
                _ => None,
            })
            .collect();
        let retreating = self
            .pokemon_of(from)
            .and_then(|pk| pk.stack.last().copied())
            .and_then(|t| self.card(t));
        let all_basic = discards.iter().all(|n| {
            self.card_named(n)
                .is_ok_and(|c| c.kind == Kind::Energy && c.basic)
        });
        if let Some(cost) = retreating.and_then(|c| c.retreat)
            && all_basic
            && discards.len() as u32 != cost
            && !self.could_change("retreat", &[])
        {
            return contra(format!(
                "{card}'s Retreat Cost is {cost}, but {} Energy were discarded",
                discards.len()
            ));
        }
        for sub in &e.subs {
            match &sub.event {
                // The Retreat Cost: Energy discarded from the retreating Pokémon.
                SubEvent::Discarded { card: Some(name), .. } => {
                    let attached = self
                        .pokemon_of(from)
                        .map(|pk| pk.attached.clone())
                        .unwrap_or_default();
                    let Some(&c) = attached.iter().find(|&&c| self.name_of(c) == Some(name.as_str())) else {
                        return contra(format!("{card} had no {name} attached"));
                    };
                    self.change(ChangeKind::Move {
                        cards: vec![c],
                        to: to(Zone::Discard),
                    })?;
                }
                _ => {
                    return Err(Failure::Hard(
                        "the importer can't read this part of a retreat yet".into(),
                    ));
                }
            }
        }
        self.change(ChangeKind::Switch {
            player: who,
            bench: target,
        })?;
        self.end()
    }

    fn used_line(&mut self, u: &Used, subs: &[Sub]) -> R<()> {
        let ability = !table::SECOND_ATTACK.contains(&u.what.as_str())
            && self.pokemon(u.who).any(|(_, pk)| {
                self.top_name(pk) == Some(&u.pokemon)
                    && pk
                        .stack
                        .last()
                        .and_then(|&top| self.card(top))
                        .is_some_and(|c| c.has_ability(&u.what))
            });
        if ability {
            let id = self.pick_ability_user(u.who, &u.pokemon, &u.what)?;
            let top = self
                .pokemon_of(id)
                .and_then(|pk| pk.stack.last().copied())
                .expect("in play");
            let data = self.card(top).expect("in play, so known");
            self.used.insert(u.pokemon.clone());
            self.begin(
                ActionKind::UseAbility {
                    player: u.who,
                    pokemon: id,
                },
                false,
            )?;
            self.effect = Some((data.clone(), Some(u.what.clone())));
            for sub in subs {
                self.effect_sub(sub)?;
            }
            return self.end();
        }
        let id = self.pick_pokemon_active_first(
            u.who,
            &u.pokemon,
            format!("Which {} used {}?", u.pokemon, u.what),
        )?;
        let top = self
            .pokemon_of(id)
            .and_then(|pk| pk.stack.last().copied())
            .expect("in play");
        let data = self.card(top).expect("in play, so known");
        if data.has_ability(&u.what) {
            self.used.insert(u.pokemon.clone());
            if table::SECOND_ATTACK.contains(&u.what.as_str()) {
                let second = subs.iter().find_map(|s| match &s.event {
                    SubEvent::Used(u2) => Some(u2.clone()),
                    _ => None,
                });
                let Some(second) = second else {
                    return Err(Failure::Hard(format!("{} has no attack after it", u.what)));
                };
                return self.attack(id, data, &second, subs);
            }
            self.begin(
                ActionKind::UseAbility {
                    player: u.who,
                    pokemon: id,
                },
                false,
            )?;
            self.effect = Some((data.clone(), Some(u.what.clone())));
            for sub in subs {
                self.effect_sub(sub)?;
            }
            return self.end();
        }
        self.attack(id, data, u, subs)
    }

    fn attack(&mut self, id: Id, data: &Card, u: &Used, subs: &[Sub]) -> R<()> {
        let Some(index) = data.attack_index(&u.what) else {
            return contra(format!(
                "{} has no attack or Ability called {}",
                data.name, u.what
            ));
        };
        if self.state.players[u.who as usize]
            .active
            .as_ref()
            .map(|a| a.stack[0])
            != Some(id)
        {
            return contra(format!("{} attacked from the Bench", data.name));
        }
        self.check_cost(id, data, index)?;
        self.begin(
            ActionKind::Attack {
                player: u.who,
                pokemon: id,
                attack: index,
                from: None,
            },
            false,
        )?;
        self.effect = Some((data.clone(), Some(u.what.clone())));
        if let Some((owner, name, amount)) = &u.target {
            let target =
                self.pick_pokemon_active_first(*owner, name, format!("Which {name} took the damage?"))?;
            self.check_weakness(data, target, name, u, *amount)?;
            if *amount > 0 {
                self.change(ChangeKind::Damage {
                    pokemon: target,
                    amount: *amount,
                })?;
            }
        }
        for sub in subs {
            match &sub.event {
                SubEvent::DamageBreakdown => {
                    for b in &sub.bullets {
                        // "(Pokémon Tool) Binding Mochi: 40 damage": the attacker holds it.
                        if let Some(rest) = b.strip_prefix("(Pokémon Tool) ")
                            && let Some((tool, _)) = rest.split_once(": ")
                        {
                            let attached = self
                                .pokemon_of(id)
                                .map(|pk| pk.attached.clone())
                                .unwrap_or_default();
                            if !attached.iter().any(|&c| self.name_of(c) == Some(tool)) {
                                return contra(format!(
                                    "the damage breakdown names {tool}, but {} didn't have it",
                                    data.name
                                ));
                            }
                        }
                    }
                }
                SubEvent::Used(_) | SubEvent::Chose { .. } => {}
                _ => self.effect_sub(sub)?,
            }
        }
        self.end()
    }

    /// The attack's cost must be payable with the Energy attached, unless something in play
    /// could change costs or a non-Basic Energy (which may provide more) is attached.
    fn check_cost(&self, id: Id, data: &Card, index: u8) -> R<()> {
        let cost = &data.attacks[index as usize].cost;
        let attached = self
            .pokemon_of(id)
            .map(|pk| pk.attached.clone())
            .unwrap_or_default();
        let mut have: Vec<&str> = Vec::new();
        for &a in &attached {
            let Some(c) = self.card(a) else { return Ok(()) };
            if c.kind != Kind::Energy {
                continue;
            }
            match (&c.provides, c.basic) {
                (Some(t), true) => have.push(t),
                _ => return Ok(()),
            }
        }
        if self.could_change("cost", &["retreat cost"]) {
            return Ok(());
        }
        let mut colorless = 0;
        for t in cost {
            if t == "Colorless" {
                colorless += 1;
            } else if let Some(i) = have.iter().position(|h| h == t) {
                have.remove(i);
            } else {
                return contra(format!(
                    "{} couldn't pay for {}",
                    data.name, data.attacks[index as usize].name
                ));
            }
        }
        if have.len() < colorless {
            return contra(format!(
                "{} couldn't pay for {}",
                data.name, data.attacks[index as usize].name
            ));
        }
        Ok(())
    }

    /// Weakness and Resistance: the log says when they applied, so the target's card and the
    /// attacker's type must agree with it, both when a line says so and when none does.
    /// Only for the Active (the Bench has no Weakness or Resistance), and only when nothing
    /// in play could change them.
    fn check_weakness(&self, attacker: &Card, target: Id, name: &str, u: &Used, amount: u32) -> R<()> {
        let active = self
            .state
            .players
            .iter()
            .any(|ps| ps.active.as_ref().map(|a| a.stack[0]) == Some(target));
        let top = self
            .pokemon_of(target)
            .and_then(|pk| pk.stack.last().copied())
            .and_then(|t| self.card(t));
        let Some(card) = top else { return Ok(()) };
        let blocked = |what| self.could_change(what, Self::WR_TIMING) || self.could_change("type", &[]);
        let checks = [
            (&u.weakness, &card.weakness, "weakness", "weak"),
            (&u.resistance, &card.resistance, "resistance", "resistant"),
        ];
        for (logged, has, what, adj) in checks {
            if blocked(what) {
                continue;
            }
            match logged {
                Some(t) => {
                    if has.as_deref() != Some(t.as_str()) {
                        return contra(format!("{name} isn't {adj} to {t}"));
                    }
                    if !attacker.types.contains(t) {
                        return contra(format!("{} isn't {t} type", attacker.name));
                    }
                }
                None => {
                    if active
                        && amount > 0
                        && let Some(t) = has
                        && attacker.types.contains(t)
                    {
                        return contra(format!("{name} is {adj} to {t}, but the log doesn't apply it"));
                    }
                }
            }
        }
        Ok(())
    }

    fn knock_out(&mut self, i: usize, e: &Entry, who: Player, card: &str) -> R<()> {
        // Only a Pokémon with enough damage can be Knocked Out (unless a Tool or something
        // else in play could have changed its HP).
        let hp_changed = self.could_change(" hp", &[]);
        let ids: Vec<Id> = self
            .pokemon(who)
            .filter(|(_, pk)| self.top_name(pk) == Some(card))
            .filter(|(_, pk)| {
                let hp = pk.stack.last().and_then(|&t| self.card(t)).and_then(|c| c.hp);
                let tool = pk
                    .attached
                    .iter()
                    .any(|&a| self.card(a).is_some_and(Card::is_tool));
                tool || hp_changed || hp.is_none_or(|hp| pk.counters * 10 >= hp)
            })
            .map(|(_, pk)| pk.stack[0])
            .collect();
        if ids.is_empty() {
            return contra(format!(
                "{} had no {card} with enough damage to be Knocked Out",
                player_name(who)
            ));
        }
        let id = self.choose_instance(ids, format!("Which {card} was Knocked Out?"));
        let mut listed: Vec<String> = e
            .subs
            .iter()
            .filter(|s| matches!(s.event, SubEvent::CardsDiscardedFrom { .. }))
            .flat_map(|s| s.names())
            .collect();
        while let Some(d) = self.next_if(
            i,
            |ev| matches!(ev, Event::DiscardedFrom { who: w, pokemon, .. } if *w == who && pokemon == card),
        ) {
            let Event::DiscardedFrom { card: c, .. } = &d.event else {
                unreachable!()
            };
            listed.push(c.clone());
        }
        let pk = self.pokemon_of(id).expect("in play").clone();
        let top = *pk.stack.last().expect("a Pokémon has cards");
        let rest: Vec<Id> = pk
            .attached
            .iter()
            .chain(&pk.stack[..pk.stack.len() - 1])
            .copied()
            .collect();
        let rest_names: Vec<String> = rest
            .iter()
            .map(|&c| self.name_of(c).unwrap_or("?").to_string())
            .collect();
        if sorted(listed.clone()) != sorted(rest_names.clone()) {
            return contra(format!(
                "the Knock Out discards ({}) don't match {card}'s cards ({})",
                listed.join(", "),
                rest_names.join(", ")
            ));
        }
        self.begin(ActionKind::KnockOut { pokemon: id }, false)?;
        if !rest.is_empty() {
            self.change(ChangeKind::Move {
                cards: rest,
                to: to(Zone::Discard),
            })?;
        }
        // Live doesn't list the Knocked Out card itself.
        self.change_flagged(
            ChangeKind::Move {
                cards: vec![top],
                to: to(Zone::Discard),
            },
            true,
        )?;
        self.end()
    }

    fn take_prizes(&mut self, i: usize, who: Player, count: u32) -> R<()> {
        self.begin(ActionKind::TakePrizes { player: who, count }, false)?;
        for _ in 0..count {
            let Some(a) = self.next_if(
                i,
                |ev| matches!(ev, Event::AddedToHand { who: w, .. } if *w == who),
            ) else {
                return Err(Failure::Hard(
                    "fewer prize cards than the log says were taken".into(),
                ));
            };
            let Event::AddedToHand { card, .. } = &a.event else {
                unreachable!()
            };
            let prizes = self.state.players[who as usize].prizes.clone();
            let (id, print) = match card {
                Some(name) => {
                    // A prize known from being taken, else an unknown one. Never one you
                    // filled in: those are the prizes you didn't take.
                    let known = prizes
                        .iter()
                        .copied()
                        .find(|&p| !self.filled.contains(&p) && self.name_of(p) == Some(name.as_str()));
                    let unknown = || prizes.iter().copied().find(|&p| self.state.print_of(p).is_none());
                    match (known, unknown()) {
                        (Some(id), _) => (id, None),
                        (None, Some(id)) => (id, Some(self.print_for(who, name)?)),
                        (None, None) => return contra(format!("none of the prizes left could be {name}")),
                    }
                }
                None => match prizes.first() {
                    Some(&p) => (p, None),
                    None => return contra("no prizes left"),
                },
            };
            if let Some(print) = print {
                self.change(ChangeKind::Reveal {
                    cards: BTreeMap::from([(id, print)]),
                    to: Viewer::Player(who),
                })?;
            }
            if who == YOU
                && let Some(print) = self.state.print_of(id)
            {
                self.taken.push(print.to_string());
            }
            self.change(ChangeKind::Move {
                cards: vec![id],
                to: hand(who),
            })?;
        }
        self.end()
    }

    /// A sub-entry of a played card, an Ability, an attack or a trigger.
    fn effect_sub(&mut self, sub: &Sub) -> R<()> {
        match &sub.event {
            SubEvent::Drew { who, card, count } => {
                let names = card.clone().map(|c| vec![c]).unwrap_or_else(|| sub.names());
                if !names.is_empty() && names.len() as u32 != *count {
                    return Err(Failure::Hard("the list doesn't match the number of cards".into()));
                }
                let fetch = match &self.effect {
                    Some((c, part)) => table::fetch(c, part.as_deref()),
                    None => Fetch::Draw,
                };
                let cards = self.new_cards(*who, &names, *count)?;
                match fetch {
                    Fetch::Draw => self.change(ChangeKind::Draw { player: *who, cards }),
                    Fetch::Search { whole_deck } => {
                        if whole_deck {
                            self.look_at_deck(*who)?;
                        }
                        self.change(ChangeKind::FromDeck {
                            player: *who,
                            cards,
                            to: hand(*who),
                            seen: None,
                        })
                    }
                }
            }
            SubEvent::DrewToBench { who, count } => {
                let names = sub.names();
                if names.len() as u32 != *count {
                    return Err(Failure::Hard("the list doesn't match the number of cards".into()));
                }
                self.look_at_deck(*who)?;
                let cards = self.new_cards(*who, &names, *count)?;
                self.fresh.extend(cards.iter().map(|c| c.id));
                self.change(ChangeKind::FromDeck {
                    player: *who,
                    cards,
                    to: to(Zone::Bench),
                    seen: None,
                })
            }
            SubEvent::Discarded { who, card, count } => {
                let names = card.clone().map(|c| vec![c]).unwrap_or_else(|| sub.names());
                if names.len() as u32 != *count {
                    return Err(Failure::Hard("discarded cards the log doesn't name".into()));
                }
                // A look at the top discards the cards it didn't take (Explorer's Guidance).
                let fetch = self
                    .effect
                    .as_ref()
                    .map(|(c, part)| table::fetch(c, part.as_deref()));
                if fetch == Some(Fetch::Search { whole_deck: false }) {
                    let cards = self.new_cards(*who, &names, *count)?;
                    return self.change(ChangeKind::FromDeck {
                        player: *who,
                        cards,
                        to: to(Zone::Discard),
                        seen: None,
                    });
                }
                for name in names {
                    let (id, print) = self.hand_pick(*who, &name, format!("Which {name} was discarded?"))?;
                    self.reveal(id, print)?;
                    self.change(ChangeKind::Move {
                        cards: vec![id],
                        to: to(Zone::Discard),
                    })?;
                }
                Ok(())
            }
            SubEvent::Shuffled { who } => self.change(ChangeKind::Shuffle { player: *who }),
            SubEvent::ShuffledInto { who, card, count } => {
                // Live's "shuffled N cards into their deck" so far always means the whole hand
                // (Lillie's Determination, Judge).
                let hand_ids = self.state.players[*who as usize].hand.clone();
                if hand_ids.len() as u32 != *count {
                    return contra(format!(
                        "{} shuffled {count} cards into the deck, but had {} in hand",
                        player_name(*who),
                        hand_ids.len()
                    ));
                }
                let names = card.clone().map(|c| vec![c]).unwrap_or_else(|| sub.names());
                if !names.is_empty() {
                    let in_hand: Vec<String> = hand_ids
                        .iter()
                        .map(|&id| self.name_of(id).unwrap_or("?").to_string())
                        .collect();
                    if sorted(in_hand) != sorted(names) {
                        return contra("the cards shuffled into the deck aren't the cards in hand");
                    }
                }
                self.change(ChangeKind::ToDeck {
                    cards: hand_ids,
                    pos: DeckPos::Pool,
                })?;
                self.change(ChangeKind::Shuffle { player: *who })
            }
            SubEvent::MovedToHand {
                who,
                owner,
                card,
                count,
            } => {
                let names = card.clone().map(|c| vec![c]).unwrap_or_else(|| sub.names());
                if names.len() as u32 != *count {
                    return Err(Failure::Hard("the list doesn't match the number of cards".into()));
                }
                for name in names {
                    let attached = self
                        .healed
                        .and_then(|h| self.pokemon_of(h))
                        .map(|pk| pk.attached.clone())
                        .unwrap_or_default();
                    let from = if attached.is_empty() {
                        self.state.players[*owner as usize].discard.clone()
                    } else {
                        attached
                    };
                    let ids: Vec<Id> = from
                        .into_iter()
                        .filter(|&id| self.name_of(id) == Some(name.as_str()))
                        .collect();
                    if ids.is_empty() {
                        return contra(match self.healed {
                            Some(_) => format!("no {name} attached to the healed Pokémon"),
                            None => format!("no {name} in the discard pile"),
                        });
                    }
                    let id = self.choose_instance(ids, format!("Which {name} went back to the hand?"));
                    self.change(ChangeKind::Move {
                        cards: vec![id],
                        to: hand(*who),
                    })?;
                }
                Ok(())
            }
            SubEvent::Healed {
                owner,
                pokemon,
                amount,
            } => {
                let id = self.pick_pokemon(*owner, pokemon, None, format!("Which {pokemon} was healed?"))?;
                self.healed = Some(id);
                self.change(ChangeKind::Heal {
                    pokemon: id,
                    amount: *amount,
                })
            }
            SubEvent::SwitchedWith {
                owner,
                from,
                to: active,
            } => {
                if self.active_named(*owner, active).is_none() {
                    return contra(format!("{active} wasn't the Active Pokémon"));
                }
                let id = self.pick_pokemon(
                    *owner,
                    from,
                    Some(Spot::Bench),
                    format!("Which {from} was switched in?"),
                )?;
                self.change(ChangeKind::Switch {
                    player: *owner,
                    bench: id,
                })
            }
            SubEvent::Condition {
                owner,
                pokemon,
                condition,
            } => {
                let Some(kind) = condition_kind(condition) else {
                    return Err(Failure::Hard(format!("unknown Special Condition {condition}")));
                };
                let id = self.pick_pokemon_active_first(
                    *owner,
                    pokemon,
                    format!("Which {pokemon} is now {condition}?"),
                )?;
                self.change(ChangeKind::Condition {
                    pokemon: id,
                    add: Some(kind),
                    remove: None,
                })
            }
            SubEvent::Recovered { owner, pokemon } => {
                let id =
                    self.pick_pokemon_active_first(*owner, pokemon, format!("Which {pokemon} recovered?"))?;
                let c = self.pokemon_of(id).expect("in play").conditions;
                let mut kinds: Vec<ConditionKind> = c.rotation.into_iter().collect();
                if c.poisoned {
                    kinds.push(ConditionKind::Poisoned);
                }
                if c.burned {
                    kinds.push(ConditionKind::Burned);
                }
                for kind in kinds {
                    self.change(ChangeKind::Condition {
                        pokemon: id,
                        add: None,
                        remove: Some(kind),
                    })?;
                }
                Ok(())
            }
            SubEvent::DamageBreakdown | SubEvent::Used(_) | SubEvent::Chose { .. } => Ok(()),
            SubEvent::Drawn | SubEvent::MulliganReveal | SubEvent::CardsDiscardedFrom { .. } => {
                Err(Failure::Hard("the importer can't place this line yet".into()))
            }
        }
    }

    /// Your whole-deck searches: you saw your deck. The record knows what you saw only if
    /// it knows the whole pool (all your prizes filled in).
    fn look_at_deck(&mut self, who: Player) -> R<()> {
        if who != YOU {
            return Ok(());
        }
        let contents = self.state.players[YOU as usize].deck.contents.clone();
        self.change(ChangeKind::LookAtDeck {
            player: who,
            contents,
        })
    }
}
