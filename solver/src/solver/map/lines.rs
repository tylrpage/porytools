//! The lines (ADR 0010, "The engine is asked"): from the goal piece down its ways, each way's
//! needs made first, then the way's play proposed to the engine, which decides. A refused play
//! drops the line (ADR 0007). A chance step on a play (a draw, the first deck search's
//! `Prizes` chance, a coin flip) branches over the outcomes the map tells apart (the draw
//! groups, `chance.rs`); after the play, at each outcome **the map is read again** from the
//! goal (`Lines::value`), so no play before a chance step depends on its outcome. A line's
//! ends are where the goal holds; its odds their chances summed; the best line is taken, so
//! two ways that conflict (one moves away what the other needs) are each tried and the better
//! kept. A way whose play leaves its piece
//! short (one Energy of a Retreat Cost of two) is followed by the piece's other ways from
//! there, each way once. A way to a piece the
//! engine works out (the Retreat Cost paid) is played with the card and place the engine found
//! bring it nearer on a copy of the position (`Map::nearer`), and dropped when none does.

use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Put, Session};
use crate::game::state::Pokemon;
use crate::game::{Id, Player};
use crate::solver::Move;

use super::catalogue::{Action, Source};
use super::chance;
use super::graph::{At, Map, Piece};
use crate::solver::facts::Spot;

/// A play's ends: each session after it, its chance, the play to it, and whether a chance step
/// was on the way.
type Ends<'c> = Vec<(Session<'c>, f64, MapPlay, bool)>;

/// How deep the map is read again after chance steps on one line, at most: each read follows
/// a chance step that spends a card or a limit of the turn, so a real line stays far below it.
const MAX_READS: usize = 64;

/// One play of a line: what it is, and the commands and answers that play it.
#[derive(Clone, Debug, PartialEq)]
pub struct MapPlay {
    /// The way played, for the dump and the tests ("retreat", "Switch", "Kieran, mode 1").
    pub way: String,
    pub moves: Vec<Move>,
}

/// A line the search tried: its plays, and how it ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tried {
    /// The way the line ends with.
    pub(crate) way: usize,
    pub(crate) plays: Vec<MapPlay>,
    /// The chance of the outcomes the line passed through (1 with no chance step on it).
    pub(crate) p: f64,
    pub(crate) end: End,
}

/// How a line tried ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum End {
    /// The piece it serves holds after it.
    Makes,
    /// Played, the piece still short: the piece's other ways follow.
    Short,
    /// A chance step was on it: the map read again from the goal at this outcome, which then
    /// makes the goal with this chance.
    ReadAgain(f64),
    /// Why the line was dropped.
    Dropped(String),
}

/// One end of a line: the session there, its chance from where the line began, and the plays
/// to it (a chance step's outcome among their moves).
#[derive(Clone)]
pub(crate) struct Branch<'c> {
    pub(crate) s: Session<'c>,
    pub(crate) p: f64,
    pub(crate) plays: Vec<MapPlay>,
    /// Past a chance step, the map read again from the goal: the goal holds here, `p` is
    /// final, and nothing more is played on this end.
    pub(crate) done: bool,
}

/// A line that makes a piece: its ends where the piece holds. Its odds are their chances
/// summed; an outcome where it fails has no end.
pub(crate) type Made<'c> = Vec<Branch<'c>>;

/// A line's odds.
pub(crate) fn odds(line: &Made) -> f64 {
    line.iter().map(|b| b.p).sum()
}

/// A line's likeliest end (the first of the likeliest).
pub(crate) fn likeliest<'a, 'c>(line: &'a Made<'c>) -> &'a Branch<'c> {
    let mut best = &line[0];
    for b in line {
        if b.p > best.p + 1e-12 {
            best = b;
        }
    }
    best
}

/// The best of the lines: the highest odds, then the fewest plays to its likeliest end, then
/// the first in the map's order.
pub(crate) fn best(lines: Vec<Made>) -> Option<Made> {
    let mut out: Option<Made> = None;
    for line in lines {
        let better = match &out {
            None => true,
            Some(b) => {
                let (a, o) = (odds(&line), odds(b));
                a > o + 1e-12 || (a > o - 1e-12 && likeliest(&line).plays.len() < likeliest(b).plays.len())
            }
        };
        if better {
            out = Some(line);
        }
    }
    out
}

pub(crate) struct Lines<'m> {
    pub(crate) map: &'m Map,
    pub(crate) player: Player,
    /// Every line tried, in the order tried, for the dump.
    pub(crate) tried: Vec<Tried>,
    /// How many reads of the map are open (`value` inside `value`).
    pub(crate) reads: usize,
    /// Positions made so far (each play proposed, each chance outcome), and the most allowed:
    /// past it nothing more is played and the answer is too big.
    pub(crate) positions: std::cell::Cell<u64>,
    pub(crate) max_positions: u64,
}

impl<'m> Lines<'m> {
    /// Whether the position budget is spent.
    pub(crate) fn over(&self) -> bool {
        self.positions.get() > self.max_positions
    }

    /// Counts `n` more positions; false once past the budget.
    fn count(&self, n: usize) -> bool {
        self.positions.set(self.positions.get().saturating_add(n as u64));
        !self.over()
    }

    /// The best line to the goal from `s`, read from the map's root: its ends where the goal
    /// holds (none: 0%). At a chance step of the player's own (the draw for the turn when the
    /// analysis starts before it), each outcome the map tells apart is read on its own.
    pub(crate) fn value<'c>(&mut self, s: &Session<'c>) -> Made<'c> {
        if self.reads >= MAX_READS || self.over() {
            return Vec::new();
        }
        self.reads += 1;
        let out = match s.pause().clone() {
            Pause::Chance(chance) => {
                let mut ends = Vec::new();
                let outcomes = chance::outcomes(self.map, s, &chance, self.player).unwrap_or_default();
                if !self.count(outcomes.len()) {
                    self.reads -= 1;
                    return Vec::new();
                }
                for (outcome, p) in outcomes {
                    let mut next = s.clone();
                    if next.call(outcome.clone()).is_err() {
                        continue;
                    }
                    let play = MapPlay {
                        way: "the draw".into(),
                        moves: vec![Move::Chance { outcome }],
                    };
                    for b in self.value(&next) {
                        let mut plays = vec![play.clone()];
                        plays.extend(b.plays);
                        ends.push(Branch {
                            s: b.s,
                            p: p * b.p,
                            plays,
                            done: true,
                        });
                    }
                }
                ends
            }
            _ => best(self.make(self.map.root, s, &mut Vec::new())).unwrap_or_default(),
        };
        self.reads -= 1;
        out
    }

    /// The lines that make `piece` from `s`, the map's order kept. A piece that holds is made
    /// with no play.
    pub(crate) fn make<'c>(
        &mut self,
        piece: usize,
        s: &Session<'c>,
        above: &mut Vec<usize>,
    ) -> Vec<Made<'c>> {
        let start = Branch {
            s: s.clone(),
            p: 1.0,
            plays: Vec::new(),
            done: false,
        };
        if self.map.pieces[piece].holds(s, self.player) {
            return vec![vec![start]];
        }
        if self.map.above(piece, above) {
            return Vec::new();
        }
        above.push(piece);
        let mut made = Vec::new();
        self.ways_after(piece, &start, 0, above, &mut made);
        above.pop();
        made
    }

    /// Each way to `piece` from the `from`th on, played from `start`: at each end where it makes
    /// the piece the line is made; at each where it leaves it short, the best line of the ways
    /// after it in the map's order follows (each set of ways tried once, in that order).
    fn ways_after<'c>(
        &mut self,
        piece: usize,
        start: &Branch<'c>,
        from: usize,
        above: &mut Vec<usize>,
        made: &mut Vec<Made<'c>>,
    ) {
        let ways = self.map.ways_to[piece].clone();
        for (i, &way) in ways.iter().enumerate().skip(from) {
            let Some(ends) = self.through(way, start, above) else {
                continue;
            };
            let mut line: Made = Vec::new();
            for (end, holds) in ends {
                if holds {
                    line.push(end);
                    continue;
                }
                let mut more = Vec::new();
                self.ways_after(piece, &end, i + 1, above, &mut more);
                if let Some(more) = best(more) {
                    line.extend(more);
                }
            }
            if !line.is_empty() {
                made.push(line);
            }
        }
    }

    /// The way played from `start`, its needs made first (each by its best line, at each end
    /// of the line before it): its ends, each with whether the piece it serves holds there.
    fn through<'c>(
        &mut self,
        way: usize,
        start: &Branch<'c>,
        above: &mut Vec<usize>,
    ) -> Option<Vec<(Branch<'c>, bool)>> {
        let w = &self.map.ways[way];
        let base = start.plays.len();
        let mut branches = vec![start.clone()];
        // Ends past a chance step on a need's line: the map was read again there, so they are
        // final.
        let mut out = Vec::new();
        for &need in &w.needs {
            let mut next = Vec::new();
            for b in branches {
                let made = self.make(need, &b.s, above);
                match best(made) {
                    Some(line) => {
                        for end in line {
                            let mut plays = b.plays.clone();
                            plays.extend(end.plays);
                            let at = Branch {
                                s: end.s,
                                p: b.p * end.p,
                                plays,
                                done: end.done,
                            };
                            if at.done {
                                out.push((at, true));
                            } else {
                                next.push(at);
                            }
                        }
                    }
                    None => self.tried.push(Tried {
                        way,
                        plays: b.plays[base..].to_vec(),
                        p: b.p,
                        end: End::Dropped(format!("no line makes p{need}")),
                    }),
                }
            }
            branches = next;
            if branches.is_empty() {
                break;
            }
        }
        for b in branches {
            let drop = |lines: &mut Self, plays: &[MapPlay], why: String| {
                lines.tried.push(Tried {
                    way,
                    plays: plays[base..].to_vec(),
                    p: b.p,
                    end: End::Dropped(why),
                });
            };
            // A later need's line may have undone an earlier one: that end is dropped.
            if let Some(&lost) = w
                .needs
                .iter()
                .find(|&&n| !self.map.pieces[n].holds(&b.s, self.player))
            {
                drop(self, &b.plays, format!("p{lost} no longer holds"));
                continue;
            }
            let chosen = if self.map.pieces[w.serves].judged_by_engine() {
                match self.map.nearer(way, &b.s, self.player) {
                    Some(chosen) => Some(chosen),
                    None => {
                        let why = format!(
                            "on a copy with the card put into play, p{} is no nearer",
                            w.serves
                        );
                        drop(self, &b.plays, why);
                        continue;
                    }
                }
            } else {
                None
            };
            match self.play(way, chosen, &b.s) {
                Ok(ends) => {
                    for (at, q, play, chance) in ends {
                        let mut plays = b.plays.clone();
                        plays.push(play);
                        let p = b.p * q;
                        if chance {
                            // No play before the chance step depends on its outcome: from here
                            // the map is read again, from the goal.
                            let read = self.value(&at);
                            self.tried.push(Tried {
                                way,
                                plays: plays[base..].to_vec(),
                                p,
                                end: End::ReadAgain(odds(&read)),
                            });
                            for end in read {
                                let mut more = plays.clone();
                                more.extend(end.plays);
                                out.push((
                                    Branch {
                                        s: end.s,
                                        p: p * end.p,
                                        plays: more,
                                        done: true,
                                    },
                                    true,
                                ));
                            }
                            continue;
                        }
                        let holds = self.map.pieces[w.serves].holds(&at, self.player);
                        self.tried.push(Tried {
                            way,
                            plays: plays[base..].to_vec(),
                            p,
                            end: if holds { End::Makes } else { End::Short },
                        });
                        out.push((
                            Branch {
                                s: at,
                                p,
                                plays,
                                done: false,
                            },
                            holds,
                        ));
                    }
                }
                Err((play, why)) => {
                    let mut plays = b.plays.clone();
                    plays.extend(play);
                    drop(self, &plays, why);
                }
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Proposes the way's play to the engine from `s` and answers its choices (`drive`); with
    /// `chosen` (a way to a piece judged by the engine), the card and the place the engine
    /// found. Its ends, each with its chance and the play to it. A refused command drops the
    /// line.
    fn play<'c>(
        &self,
        way: usize,
        chosen: Option<(Id, Put)>,
        s: &Session<'c>,
    ) -> Result<Ends<'c>, (Option<MapPlay>, String)> {
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let cards = s.card_data();
        let mut label = self.map.way_name(way, cards);
        let piece = |i: Option<usize>| i.map(|i| &self.map.pieces[i]);
        let moved = piece(w.moved);
        let served = &self.map.pieces[w.serves];
        let state = s.state();
        let me = &state.players[self.player as usize];
        let passes = |p: Option<&Piece>, id: Id| {
            p.and_then(Piece::group)
                .is_some_and(|g| state.print_of(id).is_some_and(|print| g.passes(cards, print)))
        };
        let top_passes = |p: Option<&Piece>, pk: &&Pokemon| pk.stack.last().is_some_and(|&id| passes(p, id));
        let in_hand = |p: Option<&Piece>| match chosen {
            Some((card, _)) => Ok(card),
            None => me
                .hand
                .iter()
                .copied()
                .find(|&id| passes(p, id))
                .ok_or_else(|| (None, "no such card in the hand".to_string())),
        };
        let target = match chosen {
            Some((_, Put::Onto(b) | Put::Evolved(b))) => Some(b),
            _ => None,
        };
        let refused = |why: String| (None, why);
        let command = match &entry.source {
            Source::Action(Action::Retreat) => {
                // Into the Benched Pokémon the way takes from, or any when it serves another
                // piece (Energy discarded for the cost).
                let to = me
                    .bench
                    .iter()
                    .find(|pk| !matches!(moved, Some(Piece::Pokemon { .. })) || top_passes(moved, pk))
                    .map(|pk| pk.stack[0])
                    .ok_or_else(|| {
                        refused(format!("no Benched Pokémon for p{}", w.moved.unwrap_or(w.serves)))
                    })?;
                Command::Retreat { to }
            }
            Source::Action(Action::Attach) => {
                let card = in_hand(moved)?;
                let onto = match (target, served) {
                    (Some(b), _) => Some(b),
                    (None, Piece::Attached { to: At::Bench, .. }) => me.bench.first().map(|pk| pk.stack[0]),
                    (None, _) => me.active.as_ref().map(|pk| pk.stack[0]),
                }
                .ok_or_else(|| refused("no Pokémon to attach to".into()))?;
                Command::AttachEnergy { card, onto }
            }
            Source::Action(Action::Bench) => Command::PlayBasic {
                card: in_hand(moved)?,
            },
            Source::Action(Action::Evolve) => {
                let card = in_hand(moved)?;
                let onto_piece = piece(w.onto);
                let at = match served {
                    Piece::Pokemon { at: At::Active, .. } => At::Active,
                    _ => At::Bench,
                };
                let onto = target
                    .or_else(|| {
                        me.active
                            .iter()
                            .filter(|_| at == At::Active)
                            .chain(me.bench.iter().filter(|_| at == At::Bench))
                            .find(|pk| top_passes(onto_piece, pk))
                            .map(|pk| pk.stack[0])
                    })
                    .ok_or_else(|| refused("no Pokémon to evolve".into()))?;
                Command::Evolve { card, onto }
            }
            Source::Action(Action::Tool | Action::Stadium) => {
                let card = in_hand(moved)?;
                if let Some(name) = state.print_of(card).and_then(|p| cards.of_print(p)) {
                    label = name.name.clone();
                }
                Command::PlayCard { card }
            }
            Source::Trainer(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| state.print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused("not in the hand".into()))?;
                Command::PlayCard { card }
            }
            Source::Ability {
                print,
                triggered: false,
            } => {
                let pokemon = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .find(|pk| {
                        pk.stack
                            .last()
                            .is_some_and(|&id| state.print_of(id) == Some(print.as_str()))
                    })
                    .map(|pk| pk.stack[0])
                    .ok_or_else(|| refused("not in play".into()))?;
                Command::UseAbility { pokemon }
            }
            // Fired by the turn's attachment of the card from the hand, onto the Active.
            Source::AttachTrigger(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| state.print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused("not in the hand".into()))?;
                let onto = target
                    .or_else(|| me.active.as_ref().map(|pk| pk.stack[0]))
                    .ok_or_else(|| refused("no Pokémon to attach to".into()))?;
                Command::AttachEnergy { card, onto }
            }
            Source::Ability { triggered: true, .. } => {
                return Err(refused(
                    "played by benching or evolving: not proposed by the map yet".into(),
                ));
            }
        };
        let play = MapPlay {
            way: label,
            moves: vec![Move::Command {
                command: command.clone(),
            }],
        };
        if !self.count(1) {
            return Err((None, "past the position budget".into()));
        }
        let mut at = s.clone();
        if let Err(reason) = at.submit(command) {
            return Err((None, format!("refused by the engine: {reason:?}")));
        }
        self.drive(way, at, play, 0, target, false)
    }

    /// Answers the play's choices until the player's next command: a mode by the entry's
    /// (`mode` of them used so far); a Pokémon or an attached card by the pieces the way takes
    /// from and serves (`fits`); a search's card by the piece it takes from; a discard by the
    /// piece it serves when that is the discard pile, else the cards the lookup knows least; any other by its first allowed answer. A chance step of the player's (a draw,
    /// the first search's `Prizes` chance) or a coin flip branches over the outcomes the map
    /// tells apart (`chance::outcomes`), each followed on; an outcome whose play is refused
    /// has no end. A refused answer drops the line.
    #[allow(clippy::too_many_arguments)]
    fn drive<'c>(
        &self,
        way: usize,
        mut s: Session<'c>,
        mut play: MapPlay,
        mut mode: usize,
        target: Option<Id>,
        chanced: bool,
    ) -> Result<Ends<'c>, (Option<MapPlay>, String)> {
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let piece = |i: Option<usize>| i.map(|i| &self.map.pieces[i]);
        let moved = piece(w.moved);
        let served = &self.map.pieces[w.serves];
        loop {
            let picks = match s.pause().clone() {
                Pause::Commands(p) if p == self.player => return Ok(vec![(s, 1.0, play, chanced)]),
                Pause::Choice(choice) if choice.player == self.player => match choice.kind {
                    ChoiceKind::Mode => match entry.modes.get(mode) {
                        Some(&m) if choice.options.contains(&Pick::Count(m)) => {
                            mode += 1;
                            vec![Pick::Count(m)]
                        }
                        _ => return Err((Some(play), "its mode isn't offered".into())),
                    },
                    ChoiceKind::Benched | ChoiceKind::Promote | ChoiceKind::InPlay | ChoiceKind::Attached => {
                        let wanted = choice
                            .options
                            .iter()
                            .find(|pick| self.fits(&s, choice.kind, pick, moved, served, w.to, target));
                        vec![wanted.unwrap_or(&choice.options[0]).clone()]
                    }
                    ChoiceKind::Search if matches!(moved, Some(Piece::InDeck(_) | Piece::InDiscard(_))) => {
                        self.picked(&s, &choice, moved, choice.min.max(1).min(choice.max))
                    }
                    ChoiceKind::Discard | ChoiceKind::RetreatCost if choice.only.is_empty() => {
                        let wanted = if matches!(served, Piece::InDiscard(_)) {
                            moved
                        } else {
                            None
                        };
                        self.picked(&s, &choice, wanted, choice.min)
                    }
                    ChoiceKind::RetreatCost if matches!(served, Piece::InDiscard(_)) => {
                        let group = moved.and_then(Piece::group);
                        let state = s.state();
                        let cards = s.card_data();
                        let passes = |pick: &Pick| match (pick, &group) {
                            (Pick::Card(id), Some(g)) => {
                                state.print_of(*id).is_some_and(|p| g.passes(cards, p))
                            }
                            _ => false,
                        };
                        let set = choice.only.iter().find(|set| set.iter().any(passes));
                        set.unwrap_or(&choice.only[0]).clone()
                    }
                    _ => match choice.only.first() {
                        Some(set) => set.clone(),
                        None => choice.options.iter().take(choice.min as usize).cloned().collect(),
                    },
                },
                Pause::Chance(chance) => {
                    let Some(outcomes) = chance::outcomes(self.map, &s, &chance, self.player) else {
                        return Err((Some(play), "a chance step the map doesn't value".into()));
                    };
                    if !self.count(outcomes.len()) {
                        return Err((Some(play), "past the position budget".into()));
                    }
                    let mut ends = Vec::new();
                    let mut refused = None;
                    for (outcome, p) in outcomes {
                        let mut next = s.clone();
                        if let Err(reason) = next.call(outcome.clone()) {
                            refused
                                .get_or_insert((Some(play.clone()), format!("outcome refused: {reason:?}")));
                            continue;
                        }
                        let mut more = play.clone();
                        more.moves.push(Move::Chance { outcome });
                        match self.drive(way, next, more, mode, target, true) {
                            Ok(found) => {
                                ends.extend(found.into_iter().map(|(at, q, pl, c)| (at, p * q, pl, c)))
                            }
                            Err(why) => {
                                refused.get_or_insert(why);
                            }
                        }
                    }
                    return match (ends.is_empty(), refused) {
                        (true, Some(why)) => Err(why),
                        (true, None) => Err((Some(play), "no outcome".into())),
                        (false, _) => Ok(ends),
                    };
                }
                other => return Err((Some(play), format!("the engine stopped at {other:?}"))),
            };
            if let Err(reason) = s.answer(&picks) {
                return Err((Some(play), format!("answer refused by the engine: {reason:?}")));
            }
            play.moves.push(Move::Choice { picks });
        }
    }

    /// `count` of the choice's options (at least its minimum, at most its maximum): first
    /// those passing `wanted`'s cards, then those the lookup knows least (the fewest pieces met
    /// and ways it is).
    fn picked(&self, s: &Session, choice: &Choice, wanted: Option<&Piece>, count: u32) -> Vec<Pick> {
        let state = s.state();
        let cards = s.card_data();
        let print = |pick: &Pick| match pick {
            Pick::Card(id) => state.print_of(*id).map(str::to_string),
            Pick::Print(p) => Some(p.clone()),
            _ => None,
        };
        let group = wanted.and_then(Piece::group);
        let rank = |pick: &Pick| {
            let p = print(pick);
            let passes = match (&group, &p) {
                (Some(g), Some(p)) => g.passes(cards, p),
                _ => false,
            };
            let known = p
                .and_then(|p| self.map.lookup.get(&p))
                .map_or(0, |l| l.meets.len() + l.is.len());
            (!passes, known)
        };
        let mut options: Vec<(usize, &Pick)> = choice.options.iter().enumerate().collect();
        options.sort_by_key(|(i, pick)| (rank(pick), *i));
        let count = count.max(choice.min).min(choice.max) as usize;
        if group.is_some() && options.first().is_none_or(|(_, pick)| rank(pick).0) {
            // Nothing passes: only the minimum.
            return options
                .into_iter()
                .take(choice.min as usize)
                .map(|(_, p)| p.clone())
                .collect();
        }
        options.into_iter().take(count).map(|(_, p)| p.clone()).collect()
    }

    /// Whether a pick of a Pokémon or an attached card is the one the way means: a Benched
    /// Pokémon passing the piece it takes from; for a card moved between Pokémon, a card
    /// passing that piece attached at its place, then a Pokémon at the place of the piece it
    /// serves, or where the way's move puts the card; with a `target` the engine found, that
    /// Pokémon.
    #[allow(clippy::too_many_arguments)]
    fn fits(
        &self,
        s: &Session,
        kind: ChoiceKind,
        pick: &Pick,
        moved: Option<&Piece>,
        served: &Piece,
        to: Spot,
        target: Option<Id>,
    ) -> bool {
        let Pick::Card(id) = pick else {
            return false;
        };
        if let (ChoiceKind::InPlay, Some(t)) = (kind, target) {
            return *id == t;
        }
        let state = s.state();
        let cards = s.card_data();
        let me = &state.players[self.player as usize];
        let passes = |p: Option<&Piece>, id: Id| {
            p.and_then(Piece::group)
                .is_some_and(|g| state.print_of(id).is_some_and(|print| g.passes(cards, print)))
        };
        let at = |place: At| -> Vec<&Pokemon> {
            match place {
                At::Active => me.active.iter().collect(),
                At::Bench => me.bench.iter().collect(),
                At::InPlay => me.active.iter().chain(&me.bench).collect(),
            }
        };
        match kind {
            ChoiceKind::Benched | ChoiceKind::Promote => me
                .bench
                .iter()
                .find(|pk| pk.stack.contains(id))
                .and_then(|pk| pk.stack.last())
                .is_some_and(|&top| passes(moved, top)),
            ChoiceKind::Attached => match moved {
                Some(Piece::Attached { to, .. }) => {
                    at(*to).iter().any(|pk| pk.attached.contains(id)) && passes(moved, *id)
                }
                _ => false,
            },
            ChoiceKind::InPlay => {
                let place = match (served, to) {
                    (Piece::Attached { to, .. } | Piece::Pokemon { at: to, .. }, _) => *to,
                    (_, Spot::OnBench) => At::Bench,
                    _ => At::Active,
                };
                at(place).iter().any(|pk| pk.stack.contains(id))
            }
            _ => false,
        }
    }
}
