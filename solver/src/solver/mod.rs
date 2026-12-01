//! The solver (`docs/solver.md`): how often the turn player reaches a goal from a node of a
//! record, playing the best line. Expectimax over the engine's full legal commands, from the
//! record projected to the turn player's view: at each of their decisions the best option, at
//! each chance step the average over its outcomes (a draw as one outcome per set of prints).
//! Exact, not sampled.
//!
//! So far: In hand goals by the end of this turn (M6 05), In play (M6 12), Can attack and
//! Energy attached (M6 13), with the speed-ups of M6 10: copies collapsed, order pruning and a transposition
//! table (`SpeedUps`). Every part reads only the turn player's hand, Pokémon in play and the Stadium, which
//! the transposition key covers.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::{Cards, Kind};
use crate::cards;
use crate::engine::{Command, EngineError, Pause, Pick, Session};
use crate::game::queries::bench_limit;
use crate::game::state::{Phase, Pokemon};
use crate::game::{self, Player, Print, Record, RecordError, State, Viewer};

mod key;
#[cfg(test)]
mod tests;

use key::{Key, Keys};

/// Cards counted together: every print of these names, and these prints.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardGroup {
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub prints: Vec<Print>,
}

/// What the player wants to reach, checked once at the end of the horizon's turn (when they
/// would attack or end it).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "part")]
#[ts(export)]
pub enum Goal {
    /// At least `at_least` cards of the group in the player's hand.
    #[serde(rename_all = "camelCase")]
    InHand {
        cards: CardGroup,
        at_least: u32,
    },
    /// At least `at_least` cards of the group in play at `place`: the player's Pokémon by
    /// their top cards, and for `Place::InPlay` the Stadium in play too.
    #[serde(rename_all = "camelCase")]
    InPlay {
        cards: CardGroup,
        at_least: u32,
        place: Place,
    },
    /// The player's Active Pokémon is `pokemon` (its top card's name) and could use its attack
    /// `attack`: the cost paid from its attached Energy and nothing stopping it, ignoring only
    /// the going-first turn 1 rule.
    CanAttack {
        pokemon: String,
        attack: String,
    },
    /// At least `at_least` Energy attached to one of the player's Pokémon in play named
    /// `pokemon` (by its top card): Basic Energy that provides `energy`, or with none, any
    /// Energy card.
    #[serde(rename_all = "camelCase")]
    EnergyAttached {
        pokemon: String,
        #[serde(default)]
        energy: Option<String>,
        at_least: u32,
    },
    And {
        parts: Vec<Goal>,
    },
    Or {
        parts: Vec<Goal>,
    },
}

/// Where an In play part counts.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Place {
    /// The Active Spot, the Bench and the Stadium.
    InPlay,
    Active,
    Bench,
}

/// When the goal must hold by.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Horizon {
    /// The end of the turn the node is in.
    ThisTurn,
    /// The end of the player's next turn, after the opponent's turn in between played by the
    /// passive opponent (draw, then end turn), with Pokémon Checkup after each turn.
    NextTurn,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum GoalOdds {
    /// The goal holds at the node: no search.
    AlreadyTrue,
    /// How often the best line reaches the goal, 0 to 1.
    Odds { odds: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum SolveError {
    Record(RecordError),
    /// The node isn't in a player's turn (the setup, or the game is over).
    NotATurn,
    /// The record is one player's view and the node is in the other player's turn.
    NotYourTurn,
    /// The opponent has a choice to make during the turn: the solver doesn't play them yet.
    OpponentsChoice,
    /// The engine stopped on a line (a card effect it can't run yet, the step limit).
    Engine(EngineError),
    /// The search would visit more positions than it was allowed.
    TooBig,
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::Record(e) => write!(f, "{e}"),
            SolveError::NotATurn => write!(f, "the node isn't in a player's turn"),
            SolveError::NotYourTurn => write!(f, "the node is in the other player's turn"),
            SolveError::OpponentsChoice => write!(f, "the opponent has a choice during the turn"),
            SolveError::Engine(e) => write!(f, "the engine stopped: {e:?}"),
            SolveError::TooBig => write!(f, "the search is bigger than allowed"),
        }
    }
}

/// Ways the search skips work without changing an answer (`docs/solver.md`, "Search").
/// `NONE` is the plain search, the reference the others are checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedUps {
    /// Copies collapse: commands and picks that differ only by which copy of a card (the
    /// same print in the same place) are tried once.
    pub copies_collapse: bool,
    /// Order pruning: commands that don't affect each other (benching Basics, attaching,
    /// evolving different Pokémon) are tried in one order only.
    pub order_pruning: bool,
    /// A position reached again by another line (a transposition) is looked up, not searched.
    pub transpositions: bool,
}

impl SpeedUps {
    pub const NONE: SpeedUps = SpeedUps {
        copies_collapse: false,
        order_pruning: false,
        transpositions: false,
    };
    pub const ALL: SpeedUps = SpeedUps {
        copies_collapse: true,
        order_pruning: true,
        transpositions: true,
    };
}

impl Default for SpeedUps {
    fn default() -> SpeedUps {
        SpeedUps::ALL
    }
}

/// What a search did, for timings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchStats {
    /// Positions searched (each command, choice or chance step visited, lookups included).
    pub positions: u64,
    /// Positions answered from the transposition table.
    pub lookups: u64,
}

/// The odds of reaching `goal` from `node` of `record` (`None`: its start) by `horizon`,
/// knowing only what the turn player knew there.
pub fn odds(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
) -> Result<GoalOdds, SolveError> {
    odds_with(cards, record, node, goal, horizon, SpeedUps::ALL).map(|(answer, _)| answer)
}

/// As `odds`, with the speed-ups chosen, and what the search did.
pub fn odds_with(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    speed_ups: SpeedUps,
) -> Result<(GoalOdds, SearchStats), SolveError> {
    odds_within(cards, record, node, goal, horizon, speed_ups, u64::MAX)
}

/// As `odds_with`, giving up (`TooBig`) past `max_positions` positions.
pub fn odds_within(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    speed_ups: SpeedUps,
    max_positions: u64,
) -> Result<(GoalOdds, SearchStats), SolveError> {
    let seed = seed(record, node, goal);
    let open = |record: Record, passive: Option<Player>| {
        Session::at(cards, record, node, passive, seed).map_err(SolveError::Record)
    };
    let s = open(record.clone(), None)?;
    if let Pause::Stopped(e) = s.pause() {
        return Err(SolveError::Engine(e.clone()));
    }
    let state = s.state();
    let player = match state.turn_player() {
        Some(player) if state.phase == Phase::Play => player,
        _ => return Err(SolveError::NotATurn),
    };
    // Past the end of this turn the opponent is the passive opponent: they draw and end
    // their turn, keeping their real board.
    let passive = match horizon {
        Horizon::ThisTurn => None,
        Horizon::NextTurn => Some(1 - player),
    };
    // Searched on the record as the player knew it at the node: before their first deck
    // search, their prizes face down, whatever the record learns of them later.
    let seen = match record.viewpoint {
        Viewer::Player(viewer) if viewer == player => record.clone(),
        Viewer::Player(_) => return Err(SolveError::NotYourTurn),
        Viewer::All => game::project(record, player).map_err(SolveError::Record)?,
    };
    drop(s);
    let s = open(
        game::as_they_knew_it(&seen, node, player).map_err(SolveError::Record)?,
        passive,
    )?;
    let turn = s.state().turn;
    let search = Search {
        cards,
        goal,
        player,
        last_turn: match horizon {
            Horizon::ThisTurn => turn,
            Horizon::NextTurn => turn + 2,
        },
        speed_ups,
        max_positions,
        keys: Keys::new(cards),
        table: RefCell::new(HashMap::new()),
        positions: Cell::new(0),
        lookups: Cell::new(0),
    };
    // Only this turn's goal can be already true: by next turn, Checkup can change it.
    if horizon == Horizon::ThisTurn && search.holds(&s) {
        return Ok((GoalOdds::AlreadyTrue, SearchStats::default()));
    }
    let odds = search.value(&s, &[])?;
    let stats = SearchStats {
        positions: search.positions.get(),
        lookups: search.lookups.get(),
    };
    Ok((GoalOdds::Odds { odds }, stats))
}

struct Search<'a> {
    cards: &'a Cards,
    goal: &'a Goal,
    player: Player,
    /// The horizon's turn, at whose end the goal is checked.
    last_turn: u32,
    speed_ups: SpeedUps,
    max_positions: u64,
    keys: Keys<'a>,
    /// The transposition table: the odds from each position of the player's commands
    /// searched with nothing pruned by order.
    table: RefCell<HashMap<Key, f64>>,
    positions: Cell<u64>,
    lookups: Cell<u64>,
}

impl Search<'_> {
    fn holds(&self, s: &Session) -> bool {
        self.holds_part(self.goal, s)
    }

    fn holds_part(&self, goal: &Goal, s: &Session) -> bool {
        let state = s.state();
        let me = &state.players[self.player as usize];
        match goal {
            Goal::InHand { cards, at_least } => {
                let n = me
                    .hand
                    .iter()
                    .filter(|&&id| self.in_group(cards, state, id))
                    .count();
                n as u32 >= *at_least
            }
            Goal::InPlay {
                cards,
                at_least,
                place,
            } => {
                let pokemon: Vec<&Pokemon> = match place {
                    Place::InPlay => me.active.iter().chain(&me.bench).collect(),
                    Place::Active => me.active.iter().collect(),
                    Place::Bench => me.bench.iter().collect(),
                };
                // A Pokémon counts by its top card only.
                let mut counted: Vec<game::Id> =
                    pokemon.iter().filter_map(|pk| pk.stack.last().copied()).collect();
                if *place == Place::InPlay {
                    counted.extend(&state.stadium);
                }
                let n = counted
                    .iter()
                    .filter(|&&id| self.in_group(cards, state, id))
                    .count();
                n as u32 >= *at_least
            }
            Goal::CanAttack { pokemon, attack } => {
                let Some(card) = me.active.as_ref().and_then(|pk| s.card(*pk.stack.last()?)) else {
                    return false;
                };
                card.name == *pokemon
                    && card
                        .attacks
                        .iter()
                        .position(|a| a.name == *attack)
                        .is_some_and(|position| s.attack_ready(self.player, position as u8))
            }
            Goal::EnergyAttached {
                pokemon,
                energy,
                at_least,
            } => me.active.iter().chain(&me.bench).any(|pk| {
                let named = pk
                    .stack
                    .last()
                    .and_then(|&id| s.card(id))
                    .is_some_and(|c| c.name == *pokemon);
                let counted = pk
                    .attached
                    .iter()
                    .filter_map(|&id| s.card(id))
                    .filter(|c| match energy {
                        None => c.kind == Kind::Energy,
                        Some(t) => cards::energy_provided(c) == Some(t.as_str()),
                    })
                    .count();
                named && counted as u32 >= *at_least
            }),
            Goal::And { parts } => parts.iter().all(|g| self.holds_part(g, s)),
            Goal::Or { parts } => parts.iter().any(|g| self.holds_part(g, s)),
        }
    }

    fn in_group(&self, group: &CardGroup, state: &State, id: game::Id) -> bool {
        let Some(print) = state.print_of(id) else {
            return false;
        };
        group.prints.iter().any(|p| p == print)
            || self
                .cards
                .of_print(print)
                .is_some_and(|c| group.names.contains(&c.name))
    }

    fn checked(&self, s: &Session) -> f64 {
        if self.holds(s) { 1.0 } else { 0.0 }
    }

    /// The odds from this point of the turn, playing the best line. `asleep`: commands that
    /// order pruning skips here, since a line already tried plays them in another order.
    fn value(&self, s: &Session, asleep: &[Command]) -> Result<f64, SolveError> {
        self.positions.set(self.positions.get() + 1);
        if self.positions.get() > self.max_positions {
            return Err(SolveError::TooBig);
        }
        if s.state().turn > self.last_turn {
            // The horizon's turn ended on the way (an effect that ends it).
            return Ok(self.checked(s));
        }
        match s.pause() {
            Pause::Commands(player) if *player == self.player => {
                let key = if self.speed_ups.transpositions {
                    let key = self.keys.position(s, self.player);
                    if let Some(odds) = key.as_ref().and_then(|k| self.table.borrow().get(k).copied()) {
                        // Stored from a search with nothing pruned by order: its odds are at
                        // least what a pruned search would give here, and never more than this
                        // position's, so the answer stays exact.
                        self.lookups.set(self.lookups.get() + 1);
                        return Ok(odds);
                    }
                    key
                } else {
                    None
                };
                let best = self.best_command(s, asleep)?;
                if let Some(key) = key
                    && asleep.is_empty()
                {
                    self.table.borrow_mut().insert(key, best);
                }
                Ok(best)
            }
            Pause::Commands(_) => Ok(self.checked(s)),
            // The game ended before the end of the horizon's turn (no Pokémon left, the
            // opponent's last prize): the goal isn't reached.
            Pause::Ended => Ok(0.0),
            Pause::Choice(choice) if choice.player == self.player => {
                let mut best: f64 = 0.0;
                let picks = if self.speed_ups.copies_collapse {
                    let state = s.state();
                    let table = self.keys.table(state);
                    let classes: Vec<Key> = choice
                        .options
                        .iter()
                        .map(|pick| self.keys.pick(state, &table, pick))
                        .collect();
                    pick_sets_by_class(&choice.options, &classes, choice.min, choice.max)
                } else {
                    pick_sets(&choice.options, choice.min, choice.max)
                };
                for picks in picks {
                    if best == 1.0 {
                        break;
                    }
                    let mut next = s.clone();
                    next.answer(&picks).expect("an allowed answer");
                    best = best.max(self.value(&next, &[])?);
                }
                Ok(best)
            }
            Pause::Choice(_) => Err(SolveError::OpponentsChoice),
            Pause::Chance(chance) => {
                let mut sum = 0.0;
                for (outcome, p) in chance.outcomes() {
                    let mut next = s.clone();
                    next.call(outcome).expect("a possible outcome");
                    sum += p * self.value(&next, &[])?;
                }
                Ok(sum)
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
        }
    }

    /// In the horizon's turn, the best of checking the goal now (attacking or ending the turn
    /// is where it's checked) and every other legal command. In a turn before it, the best of
    /// every legal command, ending the turn included; attacking isn't tried (its damage and
    /// Knock Outs wait for the rest of the damage rules, M8).
    fn best_command(&self, s: &Session, asleep: &[Command]) -> Result<f64, SolveError> {
        let last = s.state().turn == self.last_turn;
        let mut best = if last { self.checked(s) } else { 0.0 };
        if best == 1.0 {
            return Ok(best);
        }
        let state = s.state();
        let table = self.speed_ups.copies_collapse.then(|| self.keys.table(state));
        let class = |command: &Command| match &table {
            Some(table) => self.keys.command(state, table, command),
            None => self.keys.command_exactly(command),
        };
        // Classes tried here, or asleep: a command of one of them leads where another line
        // already went.
        let mut tried: HashSet<Key> = asleep.iter().map(class).collect();
        // Commands tried here that were one action leaving the player at their next command:
        // the ones order pruning may put to sleep.
        let mut plain: Vec<Command> = Vec::new();
        for (command, verdict) in s.legal_commands() {
            let checked_instead =
                matches!(command, Command::Attack { .. }) || (last && command == Command::EndTurn);
            if verdict.is_err() || checked_instead {
                continue;
            }
            if !tried.insert(class(&command)) {
                continue;
            }
            let mut next = s.clone();
            next.submit(command.clone()).expect("a legal command runs");
            let one_action = next.record().nodes.len() == s.record().nodes.len() + 1
                && matches!(next.pause(), Pause::Commands(p) if *p == self.player);
            let sleeping: Vec<Command> = if self.speed_ups.order_pruning && one_action {
                asleep
                    .iter()
                    .chain(&plain)
                    .filter(|other| independent(s, other, &command))
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            };
            best = best.max(self.value(&next, &sleeping)?);
            if best == 1.0 {
                break;
            }
            if one_action {
                plain.push(command);
            }
        }
        Ok(best)
    }
}

/// Whether two legal commands, each one action that leaves the player at their next command,
/// don't affect each other: either can follow the other, and both orders reach the same
/// position. Benching Basics while the Bench has room for both, attaching Energy, and evolving
/// different Pokémon. Anything else (Items, Supporters, Abilities, retreating) is treated as
/// affecting everything.
fn independent(s: &Session, a: &Command, b: &Command) -> bool {
    use Command::*;
    let cards = |c: &Command| match *c {
        PlayBasic { card } => vec![card],
        AttachEnergy { card, onto } | Evolve { card, onto } => vec![card, onto],
        _ => Vec::new(),
    };
    if cards(a).iter().any(|id| cards(b).contains(id)) {
        return false;
    }
    let state = s.state();
    let Some(player) = state.turn_player() else {
        return false;
    };
    let room = bench_limit(state, player).saturating_sub(state.players[player as usize].bench.len());
    match (a, b) {
        (PlayBasic { .. }, PlayBasic { .. }) => room >= 2,
        (PlayBasic { .. }, AttachEnergy { .. } | Evolve { .. })
        | (AttachEnergy { .. } | Evolve { .. }, PlayBasic { .. })
        | (AttachEnergy { .. }, Evolve { .. })
        | (Evolve { .. }, AttachEnergy { .. })
        | (Evolve { .. }, Evolve { .. }) => true,
        _ => false,
    }
}

/// Every answer to a choice: each set of between `min` and `max` picks, a pick as many times
/// as the options list it (copies of a print are one option listed more than once).
fn pick_sets(options: &[Pick], min: u32, max: u32) -> Vec<Vec<Pick>> {
    let mut distinct: Vec<(&Pick, u32)> = Vec::new();
    for pick in options {
        match distinct.iter_mut().find(|(p, _)| *p == pick) {
            Some(entry) => entry.1 += 1,
            None => distinct.push((pick, 1)),
        }
    }
    fn go(rest: &[(&Pick, u32)], chosen: &mut Vec<Pick>, min: u32, max: u32, out: &mut Vec<Vec<Pick>>) {
        let Some(((pick, n), rest)) = rest.split_first() else {
            if chosen.len() as u32 >= min {
                out.push(chosen.clone());
            }
            return;
        };
        let room = max - chosen.len() as u32;
        for k in 0..=(*n).min(room) {
            chosen.extend(std::iter::repeat_n((*pick).clone(), k as usize));
            go(rest, chosen, min, max, out);
            chosen.truncate(chosen.len() - k as usize);
        }
    }
    let mut out = Vec::new();
    go(&distinct, &mut Vec::new(), min, max, &mut out);
    out
}

/// As `pick_sets`, with picks of the same class (copies of a card) as one option: each set
/// takes the first copies of a class.
fn pick_sets_by_class(options: &[Pick], classes: &[Key], min: u32, max: u32) -> Vec<Vec<Pick>> {
    let mut groups: Vec<(&Key, Vec<&Pick>)> = Vec::new();
    for (pick, class) in options.iter().zip(classes) {
        match groups.iter_mut().find(|(c, _)| *c == class) {
            Some((_, picks)) => picks.push(pick),
            None => groups.push((class, vec![pick])),
        }
    }
    fn go(rest: &[(&Key, Vec<&Pick>)], chosen: &mut Vec<Pick>, min: u32, max: u32, out: &mut Vec<Vec<Pick>>) {
        let Some(((_, picks), rest)) = rest.split_first() else {
            if chosen.len() as u32 >= min {
                out.push(chosen.clone());
            }
            return;
        };
        let room = (max - chosen.len() as u32) as usize;
        for k in 0..=picks.len().min(room) {
            chosen.extend(picks[..k].iter().map(|p| (*p).clone()));
            go(rest, chosen, min, max, out);
            chosen.truncate(chosen.len() - k);
        }
    }
    let mut out = Vec::new();
    go(&groups, &mut Vec::new(), min, max, &mut out);
    out
}

/// A seed from the inputs, so a rerun on the same inputs is the same run.
fn seed(record: &Record, node: Option<usize>, goal: &Goal) -> u64 {
    let goal = serde_json::to_string(goal).expect("a goal serializes");
    let node = format!("{node:?}");
    // FNV-1a.
    [record.to_json().as_bytes(), node.as_bytes(), goal.as_bytes()]
        .into_iter()
        .flatten()
        .fold(0xcbf2_9ce4_8422_2325, |h: u64, b| {
            (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)
        })
}
