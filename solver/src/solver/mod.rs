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
use crate::engine::{
    Chance, ChanceKind, Choice, ChoiceKind, Command, EngineError, Outcome, Pause, Pick, Rng, Session,
};
use crate::game::action::Coin;
use crate::game::knowledge::PrizeWeights;
use crate::game::queries::bench_limit;
use crate::game::state::{Phase, Pokemon};
use crate::game::{self, Player, Print, Record, RecordError, State, Viewer};

mod ceiling;
mod groups;
mod inert;
mod key;
mod line;
mod outs;
mod reach;
mod split;
mod sure_outs;
#[cfg(test)]
mod tests;
mod thin;

use key::{Key, Keys};
pub use line::{
    ChanceBranch, ChanceStep, Expand, GoalAnswer, LineStep, LineTree, Move, Others, answer, line_tree,
    line_tree_from, line_tree_going, line_tree_going_with, line_tree_with,
};
pub use outs::{Out, OutKind, Outs, outs};
use reach::Reacher;
pub use split::{
    Attempt, Combined, Leaf, LeafAnswer, Question, Split, attempt, combine, solve_in_order, solve_leaf, split,
};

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
    /// From the setup (node 0 of a new game, or an import's setup nodes): the end of the
    /// player's turn 1, against the passive opponent.
    YourTurn1,
    /// From the setup: the end of the player's turn 2, against the passive opponent.
    YourTurn2,
}

impl Horizon {
    /// The player's own turn count a setup horizon ends at.
    fn your_turn(self) -> Option<u32> {
        match self {
            Horizon::ThisTurn | Horizon::NextTurn => None,
            Horizon::YourTurn1 => Some(1),
            Horizon::YourTurn2 => Some(2),
        }
    }
}

/// Whether the player goes first or second, for a setup horizon where the record doesn't say.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Going {
    First,
    Second,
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
    /// The opponent has a choice to make with no allowed answer.
    OpponentsChoice,
    /// The engine stopped on a line (a card effect it can't run yet, the step limit).
    Engine(EngineError),
    /// The search would visit more positions than it was allowed.
    TooBig,
    /// A line's moves don't play from the node (`line_tree_from`).
    NotALine,
    /// A setup horizon asked at a node of a player's turn.
    NotSetup,
    /// A setup horizon from a record that doesn't say who goes first needs `Going`.
    GoingFirstOrSecond,
    /// `Going` was given, but the record says otherwise.
    GoingFixed,
    /// No opening hand can have a Basic Pokémon: the mulligans would never end.
    NoBasicPokemon,
    /// A subproblem of a split search stopped (`split.rs`): why, as its worker said.
    Leaf(String),
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::Record(e) => write!(f, "{e}"),
            SolveError::NotATurn => write!(f, "the node isn't in a player's turn"),
            SolveError::NotYourTurn => write!(f, "the node is in the other player's turn"),
            SolveError::OpponentsChoice => write!(f, "the opponent has a choice with no answer"),
            SolveError::Engine(e) => write!(f, "the engine stopped: {e:?}"),
            SolveError::TooBig => write!(f, "the search is bigger than allowed"),
            SolveError::NotALine => write!(f, "the line doesn't play from the node"),
            SolveError::NotSetup => write!(f, "the node isn't in the setup"),
            SolveError::GoingFirstOrSecond => write!(f, "say whether you go first or second"),
            SolveError::GoingFixed => write!(f, "the record says who goes first"),
            SolveError::NoBasicPokemon => write!(f, "the deck has no Basic Pokémon"),
            SolveError::Leaf(e) => write!(f, "{e}"),
        }
    }
}

/// Ways the search skips work without changing an answer (`docs/solver.md`, "Search").
/// `NONE` is the plain search, the reference the others are checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedUps {
    /// Copies collapse: commands and picks that differ only by which copy of a card (the
    /// same print in the same place) are tried once.
    pub copies_collapse: bool,
    /// Order pruning: commands that don't affect each other (benching Basics, attaching,
    /// evolving different Pokémon) are tried in one order only.
    pub order_pruning: bool,
    /// A position reached again by another line (a transposition) is looked up, not searched.
    pub transpositions: bool,
    /// Alike cards (`key.rs`): Trainers that can't be told apart for the rest of the turn
    /// (blank Items, blank Supporters, every Supporter once one is played) are one class, in
    /// commands, picks, keys, and a chance's outcomes (searched once per set of classes).
    pub alike_cards: bool,
    /// Inert cards (`inert.rs`): for a goal that reads only the hand, once the hand can't be
    /// shuffled into the deck any more this turn, cards that can't change the goal except as
    /// "some card" (Energy, blank Items and Tools, spent Supporters, Pokémon with no Ability)
    /// are one class per what searches can tell apart, as alike cards are.
    pub inert_cards: bool,
    /// Early exit (`reach.rs`): a position from which the goal can no longer be reached is
    /// worth 0 without searching it.
    pub early_exit: bool,
    /// Dominance pruning (`reach.rs`): for a goal that reads only the hand, a command that only
    /// moves a card the goal doesn't name out of the hand, with no effect of its own, can't do
    /// better than the others, so it's skipped.
    pub dominance: bool,
    /// Hints: commands that may bring the goal closer are tried first (only the order: a
    /// line reaching the goal for sure ends the search of a position sooner).
    pub hints: bool,
    /// Ceiling stop (`ceiling.rs`): in the horizon's turn, a decision stops trying commands
    /// once one reaches the chance that the goal can still be met at all (as at 100%), and a
    /// position where it can't be is worth 0.
    pub ceiling: bool,
    /// Goal-aware chance steps (M6 23, `inert.rs`): fewer classes where neither the goal nor
    /// its outs can tell cards apart (a search filter no usable card carries any more).
    pub out_classes: bool,
    /// Capped chance groups (M6 23, `groups.rs`): a chance step of the player's cards is
    /// searched in one representative per group of outcomes the goal and its outs can't tell
    /// apart, when its value is provably the whole group's.
    pub capped_groups: bool,
    /// A second copy of an Ability isn't an out (M6 33, `outs.rs`): a Pokémon isn't an out by
    /// an Ability limited to one a turn by name while one in play gives it.
    pub ability_copies: bool,
    /// Thin before the shuffle (M6 33, `thin.rs`): in the horizon's turn, for a goal in the
    /// hand, a Supporter that shuffles the hand in and draws waits while a harmless play is
    /// left.
    pub thin_before_shuffle: bool,
    /// More draws dominate (M6 33, `thin.rs`): of two Supporters that shuffle the hand in and
    /// draw, the one drawing fewer isn't played or taken by a search while the other can be.
    pub more_draws: bool,
    /// Sure-out groups (M6 34, `sure_outs.rs`): the player's draw in the horizon's turn is
    /// valued by groups built from counts of the goal's cards and the searches that find
    /// them, each group's chance by the closed form, one example hand searched per group.
    pub sure_out_groups: bool,
}

impl SpeedUps {
    pub const NONE: SpeedUps = SpeedUps {
        copies_collapse: false,
        order_pruning: false,
        transpositions: false,
        alike_cards: false,
        inert_cards: false,
        early_exit: false,
        dominance: false,
        hints: false,
        ceiling: false,
        out_classes: false,
        capped_groups: false,
        ability_copies: false,
        thin_before_shuffle: false,
        more_draws: false,
        sure_out_groups: false,
    };
    pub const ALL: SpeedUps = SpeedUps {
        copies_collapse: true,
        order_pruning: true,
        transpositions: true,
        alike_cards: true,
        inert_cards: true,
        early_exit: true,
        dominance: true,
        hints: true,
        ceiling: true,
        out_classes: true,
        capped_groups: true,
        ability_copies: true,
        thin_before_shuffle: true,
        more_draws: true,
        sure_out_groups: true,
    };
}

impl SpeedUps {
    /// Flags that only work with another on: out classes change inert cards' classes.
    const NEEDS: &[(&str, &str)] = &[("out_classes", "inert_cards")];

    fn flags(self) -> serde_json::Map<String, serde_json::Value> {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::Object(map)) => map,
            other => unreachable!("{other:?}"),
        }
    }

    fn from_flags(map: serde_json::Map<String, serde_json::Value>) -> SpeedUps {
        serde_json::from_value(serde_json::Value::Object(map)).unwrap()
    }

    fn with(self, flag: &str, on: bool) -> SpeedUps {
        let mut map = self.flags();
        map.insert(flag.to_string(), on.into());
        SpeedUps::from_flags(map)
    }

    /// Both searches' speed-ups: on in either.
    pub fn or(self, other: SpeedUps) -> SpeedUps {
        let mut map = self.flags();
        for (flag, on) in other.flags() {
            if on.as_bool() == Some(true) {
                map.insert(flag, on);
            }
        }
        SpeedUps::from_flags(map)
    }

    /// Each speed-up alone (with the ones it needs), by its flag's name. Taken from the
    /// struct's fields, so a new flag is in it the moment it exists.
    pub fn each_alone() -> Vec<(String, SpeedUps)> {
        SpeedUps::NONE
            .flags()
            .into_iter()
            .map(|(flag, _)| {
                let mut on = SpeedUps::NONE.with(&flag, true);
                for (needs, needed) in SpeedUps::NEEDS {
                    if flag == *needs {
                        on = on.with(needed, true);
                    }
                }
                (flag, on)
            })
            .collect()
    }

    /// Every speed-up but one (and the ones that need it), by the left-out flag's name.
    pub fn each_left_out() -> Vec<(String, SpeedUps)> {
        SpeedUps::ALL
            .flags()
            .into_iter()
            .map(|(flag, _)| {
                let mut off = SpeedUps::ALL.with(&flag, false);
                for (needs, needed) in SpeedUps::NEEDS {
                    if flag == *needed {
                        off = off.with(needs, false);
                    }
                }
                (flag, off)
            })
            .collect()
    }
}

impl Default for SpeedUps {
    fn default() -> SpeedUps {
        SpeedUps::ALL
    }
}

/// The fallback for a goal too big to search exactly (`docs/solver.md`, "Estimates"): each
/// chance step with more than `above` outcomes is searched over `samples` of them, drawn by
/// their chance; the rest of the search is exact. The draws are seeded from the question and
/// the chance step itself, so a rerun, or the same search split across workers, gives the same
/// estimate.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Sampling {
    pub above: u32,
    pub samples: u32,
    /// Mixed into the seed: 0 on the site; the tests vary it to see the estimates' spread.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub seed: u64,
}

impl Sampling {
    /// The outcomes drawn at a sampled step under `depth` others: a quarter as many for each
    /// (at least 4). Each is averaged over the draws of the steps above it, so its own noise
    /// counts for less, and nested steps would otherwise multiply their draws.
    pub fn at_depth(&self, depth: u32) -> u32 {
        (self.samples >> (2 * depth.min(15))).max(4).min(self.samples)
    }
}

/// A position's odds as the search worked them out: exact, or an estimate with its variance
/// (`Sampling`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Est {
    pub odds: f64,
    /// The variance of `odds` as an estimate: 0 when nothing below it was sampled.
    pub var: f64,
    /// Whether a sampled chance step went into it.
    pub sampled: bool,
}

impl Est {
    fn exact(odds: f64) -> Est {
        Est {
            odds,
            var: 0.0,
            sampled: false,
        }
    }

    /// The margin in whole percentage points of a 95% interval round the estimate (at least
    /// 1), or `None` when it's exact.
    pub fn margin(&self) -> Option<u32> {
        if !self.sampled {
            return None;
        }
        let points = (196.0 * self.var.max(0.0).sqrt() - 1e-9).ceil();
        Some((points as u32).max(1))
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
    odds_going_within(cards, record, node, goal, horizon, None, speed_ups, max_positions)
}

/// As `odds_with`, going first or second for a setup horizon whose record doesn't say who
/// goes first (node 0 of a new game).
pub fn odds_going_with(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    going: Option<Going>,
    speed_ups: SpeedUps,
) -> Result<(GoalOdds, SearchStats), SolveError> {
    odds_going_within(cards, record, node, goal, horizon, going, speed_ups, u64::MAX)
}

/// As `odds_going_with`, giving up (`TooBig`) past `max_positions` positions.
#[allow(clippy::too_many_arguments)]
pub fn odds_going_within(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    going: Option<Going>,
    speed_ups: SpeedUps,
    max_positions: u64,
) -> Result<(GoalOdds, SearchStats), SolveError> {
    let (search, s) = match open(
        cards,
        record,
        node,
        goal,
        horizon,
        going,
        speed_ups,
        max_positions,
    )? {
        Opened::AlreadyTrue => return Ok((GoalOdds::AlreadyTrue, SearchStats::default())),
        Opened::Search(search, s) => (search, s),
    };
    let odds = search.value(&s, &[])?;
    Ok((GoalOdds::Odds { odds }, search.stats()))
}

/// The goal's ceiling at `node` (`docs/solver.md`, "Ceiling stop"): the chance it can still be
/// met by the end of this turn at all, given where its cards may be.
#[cfg(test)]
pub(crate) fn ceiling(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
) -> Result<f64, SolveError> {
    match open(
        cards,
        record,
        node,
        goal,
        Horizon::ThisTurn,
        None,
        SpeedUps::ALL,
        u64::MAX,
    )? {
        Opened::AlreadyTrue => Ok(1.0),
        Opened::Search(search, s) => Ok(search.ceiling(&s).unwrap_or(1.0)),
    }
}

/// Where a search starts: the session at the node of the record as the player knew it, and
/// the search over it. Made once per answer, so its size doesn't matter.
#[allow(clippy::large_enum_variant)]
enum Opened<'a> {
    /// The goal holds at the node.
    AlreadyTrue,
    Search(Search<'a>, Session<'a>),
}

#[allow(clippy::too_many_arguments)]
fn open<'a>(
    cards: &'a Cards,
    record: &Record,
    node: Option<usize>,
    goal: &'a Goal,
    horizon: Horizon,
    going: Option<Going>,
    speed_ups: SpeedUps,
    max_positions: u64,
) -> Result<Opened<'a>, SolveError> {
    let mut opened = open_at(
        cards,
        record,
        node,
        goal,
        horizon,
        going,
        speed_ups,
        max_positions,
    )?;
    if let Opened::Search(search, _) = &mut opened {
        // The estimates' draws are seeded from the whole question.
        let asked = format!("{horizon:?}|{going:?}");
        search.seed = asked.bytes().fold(seed(record, node, goal), fnv);
    }
    Ok(opened)
}

#[allow(clippy::too_many_arguments)]
fn open_at<'a>(
    cards: &'a Cards,
    record: &Record,
    node: Option<usize>,
    goal: &'a Goal,
    horizon: Horizon,
    going: Option<Going>,
    speed_ups: SpeedUps,
    max_positions: u64,
) -> Result<Opened<'a>, SolveError> {
    if let Some(n) = horizon.your_turn() {
        return open_setup(cards, record, node, goal, n, going, speed_ups, max_positions);
    }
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
    if going.is_some_and(|going| Some(first_player(going, player)) != state.first_player) {
        return Err(SolveError::GoingFixed);
    }
    // Past the end of this turn the opponent is the passive opponent: they draw and end
    // their turn, keeping their real board.
    let passive = match horizon {
        Horizon::NextTurn => Some(1 - player),
        _ => None,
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
    let last_turn = match horizon {
        Horizon::NextTurn => turn + 2,
        _ => turn,
    };
    let search = Search::new(
        cards,
        goal,
        player,
        last_turn,
        speed_ups,
        max_positions,
        &s,
        false,
    );
    // Only this turn's goal can be already true: by next turn, Checkup can change it.
    if horizon == Horizon::ThisTurn && search.holds(&s) {
        return Ok(Opened::AlreadyTrue);
    }
    Ok(Opened::Search(search, s))
}

/// Who goes first when `player` is going first or second.
fn first_player(going: Going, player: Player) -> Player {
    match going {
        Going::First => player,
        Going::Second => 1 - player,
    }
}

/// A setup horizon (`docs/solver.md`, "From where, knowing what"): from a node of the setup,
/// by the end of the player's turn `n`, against the passive opponent from the start. The
/// player is the record's viewer (player 0, whose decklist it is, on an all-seeing record).
/// Who goes first is the record's (an import's choice, even when it comes after the node), or
/// else `going`. The coin flip and the choice are played to match it: how it was decided
/// changes nothing that follows.
#[allow(clippy::too_many_arguments)]
fn open_setup<'a>(
    cards: &'a Cards,
    record: &Record,
    node: Option<usize>,
    goal: &'a Goal,
    n: u32,
    going: Option<Going>,
    speed_ups: SpeedUps,
    max_positions: u64,
) -> Result<Opened<'a>, SolveError> {
    let state = game::fold(record, node).map_err(SolveError::Record)?;
    if state.phase != Phase::Setup {
        return Err(SolveError::NotSetup);
    }
    let player = match record.viewpoint {
        Viewer::Player(viewer) => viewer,
        Viewer::All => 0,
    };
    let fixed = game::fold(record, record.main_line_end())
        .map_err(SolveError::Record)?
        .first_player;
    let first = match (fixed, going) {
        (Some(fixed), Some(going)) if first_player(going, player) != fixed => {
            return Err(SolveError::GoingFixed);
        }
        (Some(fixed), _) => fixed,
        (None, Some(going)) => first_player(going, player),
        (None, None) => return Err(SolveError::GoingFirstOrSecond),
    };
    // The mulligans would never end (`Search::outcomes`, "Mulligans").
    let decklist = record.start.players[player as usize].deck.contents.as_ref();
    let basic = |list: &game::record::Contents| {
        list.iter()
            .any(|(print, n)| *n > 0 && cards.of_print(print).is_some_and(|c| c.is_basic_pokemon()))
    };
    if decklist.is_some_and(|list| !basic(list)) {
        return Err(SolveError::NoBasicPokemon);
    }
    let seen = match record.viewpoint {
        Viewer::All => game::project(record, player).map_err(SolveError::Record)?,
        Viewer::Player(_) => record.clone(),
    };
    let seen = game::as_they_knew_it(&seen, node, player).map_err(SolveError::Record)?;
    let mut s = Session::at(cards, seen, node, Some(1 - player), seed(record, node, goal))
        .map_err(SolveError::Record)?;
    while s.state().first_player.is_none() {
        let done = match s.pause().clone() {
            Pause::Choice(choice) if choice.kind == ChoiceKind::CallCoin => {
                s.answer(&[Pick::Coin(Coin::Heads)])
            }
            Pause::Chance(chance) if chance.kind == ChanceKind::CoinFlip => {
                s.call(Outcome::Coin(Coin::Heads))
            }
            Pause::Choice(choice) if choice.kind == ChoiceKind::GoFirst => s.answer(&[Pick::Player(first)]),
            Pause::Stopped(e) => return Err(SolveError::Engine(e)),
            _ => return Err(SolveError::NotSetup),
        };
        done.map_err(|_| SolveError::NotSetup)?;
    }
    let last_turn = if first == player { 2 * n - 1 } else { 2 * n };
    let search = Search::new(cards, goal, player, last_turn, speed_ups, max_positions, &s, true);
    Ok(Opened::Search(search, s))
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
    /// A search from the setup, against the passive opponent from the start.
    setup: bool,
    reacher: Reacher<'a>,
    /// The rules before a big draw (`thin.rs`), when they can apply.
    thin: Option<thin::Thin>,
    /// The transposition table: the odds from each position of the player's commands
    /// searched with nothing pruned by order, and from each chance step (`chance_key`).
    table: RefCell<HashMap<Key, Est>>,
    /// Estimating instead of searching big chance steps exactly, and the question's seed for
    /// their draws.
    sampling: Option<Sampling>,
    seed: u64,
    /// How many sampled chance steps the line to this position passed: a step under one
    /// draws fewer outcomes (`Sampling::at_depth`), so it's part of the key.
    sampled_depth: Cell<u32>,
    positions: Cell<u64>,
    lookups: Cell<u64>,
    /// Splitting the search into subproblems, or combining their answers (`split.rs`).
    frontier: RefCell<Option<split::Frontier>>,
    /// While splitting or combining: moves from the node, and the moves down to the
    /// subproblems.
    depth: Cell<usize>,
    path: RefCell<Vec<line::Move>>,
}

impl<'a> Search<'a> {
    /// `setup`: a search from the setup (`open_setup`).
    #[allow(clippy::too_many_arguments)]
    fn new(
        cards: &'a Cards,
        goal: &'a Goal,
        player: Player,
        last_turn: u32,
        speed_ups: SpeedUps,
        max_positions: u64,
        s: &Session,
        setup: bool,
    ) -> Search<'a> {
        let decklist = s.record().start.players[player as usize].deck.contents.clone();
        let reacher = Reacher::new(cards, player, decklist.clone());
        let mut keys = if speed_ups.alike_cards || speed_ups.inert_cards {
            let inert = speed_ups
                .inert_cards
                .then(|| inert::Inert::new(cards, goal, decklist.as_ref(), speed_ups.out_classes))
                .flatten();
            Keys::classes(cards, goal, player, last_turn, speed_ups.alike_cards, inert)
        } else {
            Keys::new(cards)
        };
        // `key.rs`, "In the setup" and "Irrelevant cards".
        if setup && speed_ups.alike_cards && !reacher.fills_deck() && nothing_known_in_deck(s, player) {
            keys = keys.in_the_setup(reach::reads_only_the_hand(goal) && reacher.blank_deck());
        }
        let thin = (speed_ups.thin_before_shuffle || speed_ups.more_draws || speed_ups.sure_out_groups)
            .then(|| thin::Thin::new(cards, goal, decklist.as_ref()))
            .flatten();
        Search {
            cards,
            goal,
            player,
            last_turn,
            speed_ups,
            max_positions,
            keys,
            setup,
            reacher,
            thin,
            table: RefCell::new(HashMap::new()),
            sampling: None,
            seed: 0,
            sampled_depth: Cell::new(0),
            positions: Cell::new(0),
            lookups: Cell::new(0),
            frontier: RefCell::new(None),
            depth: Cell::new(0),
            path: RefCell::new(Vec::new()),
        }
    }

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

    /// The ceiling at the player's commands in the horizon's turn, with the ceiling stop on.
    fn ceiling_here(&self, s: &Session) -> Option<f64> {
        let mine = matches!(s.pause(), Pause::Commands(p) if *p == self.player);
        if !(self.speed_ups.ceiling && mine && s.state().turn == self.last_turn) {
            return None;
        }
        self.ceiling(s)
    }

    /// The goal's ceiling at a position of the horizon's turn (`ceiling.rs`), with the
    /// engine's pool and weights for the prizes (`None` when the record can't be walked).
    fn ceiling(&self, s: &Session) -> Option<f64> {
        self.ceiling_of(s, false)
    }

    /// As `ceiling`, `only_prizes` as `Reacher::ceiling`'s.
    fn ceiling_of(&self, s: &Session, only_prizes: bool) -> Option<f64> {
        let state = s.state();
        let me = &state.players[self.player as usize];
        let Some(decklist) = &self.reacher.decklist else {
            return Some(1.0);
        };
        // The pool is known once the player has looked at their deck: the prizes are the cards
        // not seen less the pool.
        let prizes = if let Some(pool) = &me.deck.contents {
            let mut known = game::queries::unseen(state, decklist, self.player);
            for (print, n) in pool {
                if let Some(entry) = known.iter_mut().find(|(p, _)| p == print) {
                    entry.1 = entry.1.saturating_sub(*n);
                }
            }
            known.retain(|(_, n)| *n > 0);
            ceiling::Prizes {
                pool: Vec::new(),
                count: 0,
                known,
                weights: PrizeWeights::default(),
            }
        } else if deck_knowledge_unsure(state, self.player) {
            // Cards may have gone into the deck: the engine's pool and weights, from the
            // knowledge walk (as the position's key has them).
            let node = state.history.last().map(|step| step.node);
            let (own, weights) =
                game::knowledge::own_deck_with_weights(s.record(), node, self.player).ok()??;
            let mut pool = own.known_in_deck.clone();
            for (print, n) in &own.not_seen_yet {
                match pool.iter_mut().find(|(p, _)| p == print) {
                    Some(entry) => entry.1 += n,
                    None => pool.push((print.clone(), *n)),
                }
            }
            let count = if own.not_seen_yet.is_empty() {
                0
            } else {
                own.split_prizes
            };
            ceiling::Prizes {
                pool,
                count,
                known: Vec::new(),
                weights,
            }
        } else {
            // With nothing ever put into the deck, nothing is known in it: Not seen yet is
            // every card not seen, each set of prizes alike, and the prizes are the face-down
            // ones (as the search's `Prizes` chance has them, without folding the record).
            let count = me
                .prizes
                .iter()
                .filter(|&&id| state.print_of(id).is_none())
                .count();
            ceiling::Prizes {
                pool: game::queries::unseen(state, decklist, self.player),
                count: count as u32,
                known: Vec::new(),
                weights: PrizeWeights::default(),
            }
        };
        Some(self.reacher.ceiling(self.goal, state, &prizes, only_prizes))
    }

    fn checked(&self, s: &Session) -> f64 {
        if self.holds(s) { 1.0 } else { 0.0 }
    }

    /// The odds from this point of the turn, playing the best line. `asleep`: commands that
    /// order pruning skips here, since a line already tried plays them in another order.
    fn value(&self, s: &Session, asleep: &[Command]) -> Result<f64, SolveError> {
        self.estimate(s, asleep).map(|e| e.odds)
    }

    /// As `value`, with how good an estimate it is when big chance steps are sampled.
    fn estimate(&self, s: &Session, asleep: &[Command]) -> Result<Est, SolveError> {
        self.positions.set(self.positions.get() + 1);
        if self.positions.get() > self.max_positions {
            return Err(SolveError::TooBig);
        }
        if s.state().turn > self.last_turn {
            // The horizon's turn ended on the way (an effect that ends it).
            return Ok(Est::exact(self.checked(s)));
        }
        if let Some(value) = self.leaf_value(s, asleep) {
            return value;
        }
        match s.pause() {
            Pause::Commands(player) if *player == self.player => {
                // Only in the horizon's turn: before it, what holds now may not hold at its
                // end, and the next turn's draw brings a card.
                if self.speed_ups.early_exit && s.state().turn == self.last_turn {
                    if self.holds(s) {
                        return Ok(Est::exact(1.0));
                    }
                    if !self.reacher.possible(self.goal, s.state()) {
                        return Ok(Est::exact(0.0));
                    }
                }
                let key = if self.speed_ups.transpositions && !self.splitting() {
                    let key = self.position_key(s);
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
                let ceiling = self.ceiling_here(s);
                if ceiling == Some(0.0) {
                    return Ok(Est::exact(0.0));
                }
                let (best, _) = self.best_command(s, asleep, ceiling)?;
                if let Some(key) = key
                    && asleep.is_empty()
                {
                    self.remember(key, best);
                }
                Ok(best)
            }
            Pause::Commands(_) => Ok(Est::exact(self.checked(s))),
            // The game ended before the end of the horizon's turn (no Pokémon left, the
            // opponent's last prize): the goal isn't reached.
            Pause::Ended => Ok(Est::exact(0.0)),
            Pause::Choice(choice) if choice.player == self.player => {
                self.best_picks(s, choice).map(|(best, _)| best)
            }
            Pause::Choice(choice) => {
                // The opponent's choice: each answer a chance outcome, all equally likely.
                let mut sum = Sum::default();
                for (picks, p) in their_answers(choice)? {
                    let mut next = s.clone();
                    next.answer(&picks).expect("an allowed answer");
                    sum.add(
                        p,
                        self.deeper(|| line::Move::Choice { picks }, || self.estimate(&next, &[]))?,
                    );
                }
                Ok(sum.exact())
            }
            Pause::Chance(chance) => {
                // Sure-out groups are built from counts, before any outcome is listed.
                if let Some(draw) = self.sure_out_draw(s, chance) {
                    let key = self.chance_key(s, chance);
                    if let Some(odds) = key.as_ref().and_then(|k| self.table.borrow().get(k).copied()) {
                        self.lookups.set(self.lookups.get() + 1);
                        return Ok(odds);
                    }
                    let est = self.by_sure_out_groups(s, &draw)?;
                    if let Some(key) = key {
                        self.remember(key, est);
                    }
                    return Ok(est);
                }
                let outcomes = self.chance_outcomes(s, chance)?;
                let key = self.chance_key(s, chance);
                if let Some(odds) = key.as_ref().and_then(|k| self.table.borrow().get(k).copied()) {
                    self.lookups.set(self.lookups.get() + 1);
                    return Ok(odds);
                }
                let groups = outcomes
                    .samples
                    .is_none()
                    .then(|| self.groups(s, chance, &outcomes.list))
                    .flatten();
                let by_lines = outcomes.samples.is_none() && self.draw_by_line_reuse(s, chance);
                if groups.is_some() || by_lines {
                    let est = match groups {
                        Some(groups) => self.grouped(s, outcomes.list, groups)?,
                        None => self.by_line_reuse(s, outcomes.list)?,
                    };
                    if let Some(key) = key {
                        self.remember(key, est);
                    }
                    return Ok(est);
                }
                let mut sum = Sum::default();
                let sampled = outcomes.samples.is_some();
                for (outcome, p, _) in outcomes.list {
                    let mut next = s.clone();
                    next.call(outcome.clone()).expect("a possible outcome");
                    let est = self.below(sampled, || {
                        self.deeper(|| line::Move::Chance { outcome }, || self.estimate(&next, &[]))
                    })?;
                    sum.add(p, est);
                }
                let est = match outcomes.samples {
                    None => sum.exact(),
                    Some(n) => sum.sampled(n),
                };
                if let Some(key) = key {
                    self.remember(key, est);
                }
                Ok(est)
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
        }
    }

    /// A chance step's outcomes as the search takes them: each with its chance, or, sampling
    /// (`Sampling`) a step with more than `above` outcomes, the outcomes drawn, each with its
    /// share of the draws and how many times it was drawn. Planning a split, a step with too
    /// many outcomes to walk is `TooBig`.
    fn chance_outcomes(&self, s: &Session, chance: &Chance) -> Result<Outcomes, SolveError> {
        let Some(sampling) = self.sampling.filter(|_| self.sampled_step(s, chance)) else {
            // Each outcome is at least a position: past the cap before listing them (a 60-card
            // opening hand has over a million).
            let left = self.max_positions.saturating_sub(self.positions.get());
            if self.too_many_to_plan(chance) || self.outcome_count(s, chance) > left as f64 {
                return Err(SolveError::TooBig);
            }
            let list = self
                .outcomes(s, chance)
                .into_iter()
                .map(|(o, p)| (o, p, 0))
                .collect();
            return Ok(Outcomes { list, samples: None });
        };
        // Seeded from the step itself, not the line to it, so a position's estimate is the same
        // from every line (the transposition table and a split keep it): from the turn and
        // whose cards they are, with each card's place fixed in advance (`draw_in_order`).
        let whose = match chance.kind {
            ChanceKind::Cards { player, .. } | ChanceKind::Prizes { player, .. } => player.to_string(),
            ChanceKind::CoinFlip => "coin".to_string(),
        };
        let step = format!("{}|{}|{whose}", sampling.seed, s.state().turn)
            .bytes()
            .fold(self.seed, fnv);
        let opening = self.opening_hand(s, chance);
        let mut drawn: Vec<(Outcome, u32)> = Vec::new();
        let samples = sampling.at_depth(self.sampled_depth.get());
        for j in 0..samples {
            let mut tries = 0u32;
            let outcome = loop {
                let outcome = draw_in_order(chance, step, j, tries);
                tries += 1;
                // The opening hand only from the hands with a Basic Pokémon (`outcomes`).
                if !opening || self.has_basic(&outcome) {
                    break outcome;
                }
            };
            let outcome = self.canonical(s, chance, outcome);
            match drawn.iter_mut().find(|(o, _)| *o == outcome) {
                Some((_, n)) => *n += 1,
                None => drawn.push((outcome, 1)),
            }
        }
        let share = |n: u32| n as f64 / samples as f64;
        let list = drawn.into_iter().map(|(o, n)| (o, share(n), n)).collect();
        Ok(Outcomes {
            list,
            samples: Some(samples),
        })
    }

    /// Whether an estimate samples this chance step: more than `Sampling::above` outcomes.
    fn sampled_step(&self, s: &Session, chance: &Chance) -> bool {
        self.sampling
            .is_some_and(|sampling| self.outcome_count(s, chance) > sampling.above as f64)
    }

    /// How many outcomes `outcomes` gives the chance (sets of classes where alike or inert
    /// cards merge them), without listing them: for a draw from a deck whose contents the
    /// player doesn't know, or the opening hand, at most that many.
    fn outcome_count(&self, s: &Session, chance: &Chance) -> f64 {
        let count = match chance.kind {
            ChanceKind::Cards { count, .. } | ChanceKind::Prizes { count, .. } => count,
            ChanceKind::CoinFlip => return 2.0,
        };
        let mode = self.class_mode(s, chance);
        let mut sizes: Vec<(u32, u32)> = Vec::new();
        for (print, n) in chance.pool.iter().filter(|(_, n)| *n > 0) {
            let class = mode.map_or(u32::MAX, |mode| self.keys.print_class(print, mode));
            match sizes.iter_mut().find(|(c, _)| *c == class && class != u32::MAX) {
                Some((_, size)) => *size += n,
                None => sizes.push((class, *n)),
            }
        }
        // The sets of `count` from groups of these sizes: x^count in Π (1 + x + … + x^size).
        let mut ways = vec![0.0; count as usize + 1];
        ways[0] = 1.0;
        for (_, size) in sizes {
            let mut next = vec![0.0; count as usize + 1];
            for (k, w) in ways.iter().enumerate().filter(|(_, w)| **w > 0.0) {
                for j in 0..=(size as usize).min(count as usize - k) {
                    next[k + j] += w;
                }
            }
            ways = next;
        }
        ways[count as usize]
    }

    /// The classes a chance's outcomes merge by, as `all_outcomes` merges them: none for a
    /// coin, the opponent's cards, or with alike and inert cards off.
    fn class_mode(&self, s: &Session, chance: &Chance) -> Option<key::Mode> {
        let mine = match chance.kind {
            ChanceKind::Cards { player, .. } | ChanceKind::Prizes { player, .. } => player == self.player,
            ChanceKind::CoinFlip => false,
        };
        if !(self.speed_ups.alike_cards || self.speed_ups.inert_cards) || !mine {
            return None;
        }
        Some(self.keys.mode(s)).filter(|mode| *mode != key::Mode::Off)
    }

    /// A drawn outcome as the one `outcomes` stands it for: with classes and a pool that is
    /// the deck, the first prints of each class in the pool (as `class_sets`); else its cards
    /// in pool order (a set of cards, in any order, is one outcome).
    fn canonical(&self, s: &Session, chance: &Chance, outcome: Outcome) -> Outcome {
        let Outcome::Cards(mut prints) = outcome else {
            return outcome;
        };
        let place = |print: &Print| chance.pool.iter().position(|(p, _)| p == print);
        let whole_pool = chance.unknown.is_none();
        match self.class_mode(s, chance).filter(|_| whole_pool) {
            None => prints.sort_by_key(|print| place(print)),
            Some(mode) => {
                let mut wanted: Vec<(u32, u32)> = Vec::new();
                for print in &prints {
                    let class = self.keys.print_class(print, mode);
                    match wanted.iter_mut().find(|(c, _)| *c == class) {
                        Some((_, n)) => *n += 1,
                        None => wanted.push((class, 1)),
                    }
                }
                prints.clear();
                for (print, n) in chance.pool.iter().filter(|(_, n)| *n > 0) {
                    let class = self.keys.print_class(print, mode);
                    if let Some((_, left)) = wanted.iter_mut().find(|(c, _)| *c == class) {
                        let take = (*left).min(*n);
                        prints.extend(std::iter::repeat_n(print.clone(), take as usize));
                        *left -= take;
                    }
                }
            }
        }
        Outcome::Cards(prints)
    }

    fn has_basic(&self, outcome: &Outcome) -> bool {
        match outcome {
            Outcome::Cards(prints) => prints
                .iter()
                .any(|print| self.cards.of_print(print).is_some_and(|c| c.is_basic_pokemon())),
            Outcome::Coin(_) => false,
        }
    }

    /// Stores a position's odds in the transposition table. Past `MOST_ENTRIES` the table
    /// starts again empty, so a worker's memory stays bounded (a search past that many is
    /// slower, never different: every stored value is its key's).
    fn remember(&self, key: Key, est: Est) {
        let mut table = self.table.borrow_mut();
        if table.len() >= MOST_ENTRIES {
            table.clear();
        }
        table.insert(key, est);
    }

    /// A position's transposition key: with sampling, with how many sampled steps are above
    /// it (they set how many outcomes the steps below draw).
    fn position_key(&self, s: &Session) -> Option<Key> {
        let mut key = self.keys.position(s, self.player)?;
        if self.sampling.is_some() {
            key.push(self.sampled_depth.get());
        }
        Some(key)
    }

    /// Searching below an outcome of a chance step, sampled or not.
    fn below<T>(&self, sampled: bool, f: impl FnOnce() -> T) -> T {
        if !sampled {
            return f();
        }
        self.sampled_depth.set(self.sampled_depth.get() + 1);
        let out = f();
        self.sampled_depth.set(self.sampled_depth.get() - 1);
        out
    }

    /// A chance step's transposition key (lines reaching the same draw, e.g. Lillie's
    /// Determination's after discards in another order): the position's key, the chance
    /// itself (its pool and what's known of the deck) and what's left of the action being
    /// played, so two equal keys have the same outcomes and the same steps after each. A
    /// chance's value is its outcomes' average, never pruned, so a stored one is exact.
    fn chance_key(&self, s: &Session, chance: &Chance) -> Option<Key> {
        if !self.speed_ups.transpositions || self.splitting() {
            return None;
        }
        let position = self.position_key(s)?;
        let mut key: Key = vec![CHANCE_KEY];
        key.extend(position);
        key.extend(format!("{chance:?}|{}", s.work_left()).bytes().map(u32::from));
        Some(key)
    }

    /// A chance's outcomes, each with its chance. With alike cards, a draw or a Prizes chance
    /// of the player's has one outcome per set of classes, with the sum of their chances: the
    /// positions they lead to differ only by which alike cards are where, so they're worth the
    /// same (`key.rs`, "Alike cards").
    ///
    /// **Mulligans.** The player's opening hand (or a mulligan's redraw) has only the hands
    /// with a Basic Pokémon, each over P(Basic). A hand with none goes back and the whole deck
    /// is shuffled for the redraw: the same chance again from the same deck, and nothing else
    /// changes for the player (the passive opponent never mulligans, and their extra draws
    /// don't touch the player's cards). So the odds v = Σ_basic p·v(hand) + P(no Basic)·v, that
    /// is v = Σ_basic p·v(hand) / P(Basic), and no line ever takes a mulligan.
    fn outcomes(&self, s: &Session, chance: &Chance) -> Vec<(Outcome, f64)> {
        let all = self.all_outcomes(s, chance);
        if !self.opening_hand(s, chance) {
            return all;
        }
        let with_basic: Vec<(Outcome, f64)> = all.into_iter().filter(|(o, _)| self.has_basic(o)).collect();
        let total: f64 = with_basic.iter().map(|(_, p)| p).sum();
        with_basic.into_iter().map(|(o, p)| (o, p / total)).collect()
    }

    /// Whether the chance is the player's opening hand or a mulligan's redraw: cards to their
    /// hand in the setup, before they've placed their Pokémon.
    fn opening_hand(&self, s: &Session, chance: &Chance) -> bool {
        let state = s.state();
        matches!(chance.kind, ChanceKind::Cards { player, .. } if player == self.player)
            && state.phase == Phase::Setup
            && state.players[self.player as usize].active.is_none()
    }

    fn all_outcomes(&self, s: &Session, chance: &Chance) -> Vec<(Outcome, f64)> {
        let mine = match chance.kind {
            ChanceKind::Cards { player, .. } | ChanceKind::Prizes { player, .. } => player == self.player,
            ChanceKind::CoinFlip => false,
        };
        if !(self.speed_ups.alike_cards || self.speed_ups.inert_cards) || !mine {
            return chance.outcomes();
        }
        let mode = self.keys.mode(s);
        if mode == key::Mode::Off {
            return chance.outcomes();
        }
        // A pool that is the deck: each set of classes straight from the class counts.
        let whole_pool = match chance.kind {
            ChanceKind::Cards { count, .. } => chance.unknown.is_none().then_some(count),
            ChanceKind::Prizes { count, .. } => chance.unknown.is_none().then_some(count),
            ChanceKind::CoinFlip => None,
        };
        if let Some(count) = whole_pool {
            return self.class_sets(&chance.pool, count, mode);
        }
        let mut groups: HashMap<Vec<u32>, usize> = HashMap::new();
        let mut out: Vec<(Outcome, f64)> = Vec::new();
        for (outcome, p) in chance.outcomes() {
            let Outcome::Cards(prints) = &outcome else {
                out.push((outcome, p));
                continue;
            };
            let mut classes: Vec<u32> = prints
                .iter()
                .map(|print| self.keys.print_class(print, mode))
                .collect();
            classes.sort_unstable();
            match groups.get(&classes) {
                Some(&i) => out[i].1 += p,
                None => {
                    groups.insert(classes, out.len());
                    out.push((outcome, p));
                }
            }
        }
        out
    }

    /// The outcomes of taking `count` cards at random from `pool` (every set of them equally
    /// likely), one per set of classes: its chance is the multivariate hypergeometric one
    /// over the classes' counts, and its cards are the first prints of each class in the pool.
    fn class_sets(&self, pool: &game::record::Contents, count: u32, mode: key::Mode) -> Vec<(Outcome, f64)> {
        let mut classes: Vec<(u32, Vec<(&Print, u32)>)> = Vec::new();
        for (print, n) in pool.iter().filter(|(_, n)| *n > 0) {
            let class = self.keys.print_class(print, mode);
            match classes.iter_mut().find(|(c, _)| *c == class) {
                Some((_, prints)) => prints.push((print, *n)),
                None => classes.push((class, vec![(print, *n)])),
            }
        }
        let sizes: Vec<u32> = classes
            .iter()
            .map(|(_, prints)| prints.iter().map(|(_, n)| n).sum())
            .collect();
        let all = choose(sizes.iter().sum(), count);
        let mut out = Vec::new();
        let mut taken = vec![0u32; classes.len()];
        fn go(i: usize, left: u32, sizes: &[u32], taken: &mut Vec<u32>, out: &mut Vec<Vec<u32>>) {
            if i == sizes.len() {
                if left == 0 {
                    out.push(taken.clone());
                }
                return;
            }
            let rest: u32 = sizes[i + 1..].iter().sum();
            for k in (0..=sizes[i].min(left)).rev() {
                if left - k > rest {
                    break;
                }
                taken[i] = k;
                go(i + 1, left - k, sizes, taken, out);
            }
            taken[i] = 0;
        }
        let mut sets = Vec::new();
        go(0, count, &sizes, &mut taken, &mut sets);
        for set in sets {
            let ways: f64 = set.iter().zip(&sizes).map(|(&k, &n)| choose(n, k)).product();
            let mut prints: Vec<Print> = Vec::new();
            for (&k, (_, of)) in set.iter().zip(&classes) {
                let mut k = k;
                for (print, n) in of {
                    let take = k.min(*n);
                    prints.extend(std::iter::repeat_n((*print).clone(), take as usize));
                    k -= take;
                }
            }
            out.push((Outcome::Cards(prints), ways / all));
        }
        out
    }

    /// In the horizon's turn, the best of checking the goal now (attacking or ending the turn
    /// is where it's checked) and every other legal command. In a turn before it, the best of
    /// every legal command, ending the turn included; attacking isn't tried (its damage and
    /// Knock Outs wait for the rest of the damage rules, M8).
    /// With the best command, when one does better than checking the goal now: the command,
    /// the session after it and what sleeps there (the line tree follows it).
    /// `ceiling`: the position's (`ceiling_here`): a command reaching it is a best one.
    fn best_command<'s>(
        &self,
        s: &Session<'s>,
        asleep: &[Command],
        ceiling: Option<f64>,
    ) -> Result<(Est, Option<Chosen<'s>>), SolveError> {
        let last = s.state().turn == self.last_turn;
        let mut best = Est::exact(if last { self.checked(s) } else { 0.0 });
        let mut sampled = false;
        let mut chosen = None;
        // No line beats the ceiling; the search's sums and the ceiling's closed form may
        // differ in the last bits.
        let stop = ceiling.map_or(1.0, |c| c - CEILING_SLACK);
        if best.odds >= stop {
            return Ok((best, chosen));
        }
        let state = s.state();
        let table = self.speed_ups.copies_collapse.then(|| self.keys.table(s));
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
        let mut legal = s.legal_commands();
        if self.speed_ups.hints {
            // Only the order commands are tried in: the best of them is the same.
            legal.sort_by_key(|(command, _)| std::cmp::Reverse(self.reacher.hint(self.goal, state, command)));
        }
        // Thin before the shuffle (`thin.rs`): while a harmless play still to try here is
        // left, the Supporter that shuffles the hand in and draws waits.
        let thin = self.thin.as_ref().filter(|_| last);
        let thin_first = thin.is_some_and(|thin| {
            self.speed_ups.thin_before_shuffle
                && legal.iter().any(|(command, verdict)| {
                    verdict.is_ok()
                        && !tried.contains(&class(command))
                        && thin.harmless_play(self.cards, self.goal, state, self.player, command)
                })
        });
        // More draws dominate (`thin.rs`): the cards played by the commands still to try here.
        let played: Vec<&str> = match thin {
            Some(_) if self.speed_ups.more_draws => legal
                .iter()
                .filter(|(command, verdict)| verdict.is_ok() && !tried.contains(&class(command)))
                .filter_map(|(command, _)| match command {
                    Command::PlayCard { card } => state.print_of(*card),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        for (command, verdict) in legal {
            let checked_instead =
                matches!(command, Command::Attack { .. }) || (last && command == Command::EndTurn);
            if verdict.is_err() || checked_instead {
                continue;
            }
            if !tried.insert(class(&command)) {
                continue;
            }
            if let Some(thin) = thin
                && let Command::PlayCard { card } = command
                && let Some(print) = state.print_of(card)
                && ((thin_first && thin.shuffles_and_draws(self.cards, state, &command))
                    || thin.draws_fewer(
                        self.cards,
                        self.goal,
                        state,
                        self.player,
                        print,
                        played.iter().copied(),
                    ))
            {
                continue;
            }
            // With no card file in the deck, in every turn of a setup search (`reach.rs`):
            // nothing there damages your Pokémon, so a Benched one never keeps the game going.
            let dominance = last || (self.setup && self.reacher.blank_deck());
            if self.speed_ups.dominance && dominance && self.reacher.dominated(self.goal, state, &command) {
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
            let odds = self.deeper(
                || line::Move::Command {
                    command: command.clone(),
                },
                || self.estimate(&next, &sleeping),
            )?;
            sampled |= odds.sampled;
            if odds.odds > best.odds {
                best = odds;
                chosen = Some(Chosen {
                    command: command.clone(),
                    next,
                    asleep: sleeping,
                });
            }
            if best.odds >= stop {
                break;
            }
            if one_action {
                plain.push(command);
            }
        }
        // An estimate if any option's was: the best was picked from them.
        best.sampled |= sampled;
        Ok((best, chosen))
    }

    /// The best answer to the player's choice, with it and the session after it (none when
    /// no answer gets anywhere).
    fn best_picks<'s>(
        &self,
        s: &Session<'s>,
        choice: &Choice,
    ) -> Result<(Est, Option<Picked<'s>>), SolveError> {
        let mut best = Est::exact(0.0);
        let mut sampled = false;
        let mut chosen = None;
        let picks = if self.speed_ups.copies_collapse {
            let state = s.state();
            let table = self.keys.table(s);
            let classes: Vec<Key> = choice
                .options
                .iter()
                .map(|pick| self.keys.pick(state, &table, pick))
                .collect();
            pick_sets_by_class(&choice.options, &classes, choice.min, choice.max)
        } else {
            pick_sets(&choice.options, choice.min, choice.max)
        };
        let mut picks = picks;
        if self.speed_ups.hints {
            // Only the order answers are tried in: a search taking the goal's cards first (an
            // answer reaching the goal for sure ends the choice sooner), a discard keeping them.
            let state = s.state();
            let goal_cards = |picks: &[Pick]| {
                picks
                    .iter()
                    .filter(|pick| {
                        let print = match pick {
                            Pick::Print(print) => Some(print.as_str()),
                            Pick::Card(id) => state.print_of(*id),
                            _ => None,
                        };
                        print
                            .and_then(|p| Some((p, self.cards.of_print(p)?)))
                            .is_some_and(|(p, card)| self.goal.may_tell_apart(p, card))
                    })
                    .count()
            };
            match choice.kind {
                ChoiceKind::Search => picks.sort_by_key(|p| std::cmp::Reverse((goal_cards(p), p.len()))),
                ChoiceKind::Discard => picks.sort_by_key(|p| goal_cards(p)),
                _ => {}
            }
        }
        // More draws dominate (`thin.rs`): a search doesn't take a Supporter that draws fewer
        // while one that draws more could be taken in its place.
        let state = s.state();
        let thin = self.thin.as_ref().filter(|_| {
            self.speed_ups.more_draws && choice.kind == ChoiceKind::Search && state.turn == self.last_turn
        });
        fn print_of<'p>(state: &'p State, pick: &'p Pick) -> Option<&'p str> {
            match pick {
                Pick::Print(print) => Some(print.as_str()),
                Pick::Card(id) => state.print_of(*id),
                _ => None,
            }
        }
        for picks in picks {
            if best.odds == 1.0 {
                break;
            }
            if let Some(thin) = thin {
                let left = choice
                    .options
                    .iter()
                    .filter(|o| !picks.contains(o))
                    .filter_map(|o| print_of(state, o));
                let fewer = picks.iter().filter_map(|p| print_of(state, p)).any(|print| {
                    thin.draws_fewer(self.cards, self.goal, state, self.player, print, left.clone())
                });
                if fewer {
                    continue;
                }
            }
            let mut next = s.clone();
            next.answer(&picks).expect("an allowed answer");
            let odds = self.deeper(
                || line::Move::Choice { picks: picks.clone() },
                || self.estimate(&next, &[]),
            )?;
            sampled |= odds.sampled;
            if odds.odds > best.odds {
                best = odds;
                chosen = Some((picks, next));
            }
        }
        best.sampled |= sampled;
        Ok((best, chosen))
    }

    fn stats(&self) -> SearchStats {
        SearchStats {
            positions: self.positions.get(),
            lookups: self.lookups.get(),
        }
    }
}

/// How far below the ceiling a command's odds may be and still reach it: floating-point sums.
const CEILING_SLACK: f64 = 1e-12;

/// The most entries in a transposition table (a few hundred bytes each).
const MOST_ENTRIES: usize = 1 << 17;

/// The first number of a chance step's key: a position's key starts with its phase (0 to 2).
const CHANCE_KEY: u32 = u32::MAX;

/// Whether no card the player saw went into their deck (before their first search). Before
/// the prizes are set the whole deck is known, and only a mulligan shows cards going in.
fn nothing_known_in_deck(s: &Session, player: Player) -> bool {
    let me = &s.state().players[player as usize];
    if me.prizes.is_empty() {
        return me.mulligans == 0;
    }
    let node = s.state().history.last().map(|step| step.node);
    game::knowledge(s.record(), node, player)
        .ok()
        .and_then(|known| known.players[player as usize].own_deck.clone())
        .is_some_and(|own| own.known_in_deck.is_empty())
}

/// Whether, since the setup, a card may have gone into the player's deck (then what they
/// know of it may hold cards they saw, `OwnDeck::known_in_deck`, and the prizes' weights may
/// be uneven), or they looked at it with the record not holding what they saw (a Live log
/// that didn't list a search). Any card put into a deck counts: one put into the pool loses
/// its id, so whose it was isn't in the state any more, and counting the opponent's only
/// costs the knowledge walk. A mulligan in the setup doesn't count: the prizes are dealt
/// after it.
fn deck_knowledge_unsure(state: &State, player: Player) -> bool {
    use game::action::ChangeKind;
    state
        .history
        .iter()
        .filter(|step| step.turn > 0)
        .flat_map(|step| &step.action.changes)
        .any(|c| match &c.kind {
            ChangeKind::ToDeck { .. } => true,
            ChangeKind::LookAtDeck { player: p, .. } => *p == player,
            _ => false,
        })
}

/// A chance step's outcomes as the search takes them (`Search::chance_outcomes`): each with
/// its weight (its chance, or its share of the draws) and how many times it was drawn.
/// `samples`: how many were drawn, for a sampled step.
struct Outcomes {
    list: Vec<(Outcome, f64, u32)>,
    samples: Option<u32>,
}

/// A chance step's odds added up over its outcomes, with the variance of the estimate.
#[derive(Default)]
struct Sum {
    odds: f64,
    /// The outcomes' own variances, weighted.
    var: f64,
    sampled: bool,
    /// Each outcome's weight and odds.
    terms: Vec<(f64, f64)>,
}

impl Sum {
    fn add(&mut self, weight: f64, est: Est) {
        self.odds += weight * est.odds;
        self.var += weight * weight * est.var;
        self.sampled |= est.sampled;
        self.terms.push((weight, est.odds));
    }

    /// Every outcome with its chance.
    fn exact(&self) -> Est {
        Est {
            // Chances summed in another order can end a rounding error above 1.
            odds: at_most_1(self.odds),
            var: self.var,
            sampled: self.sampled,
        }
    }

    /// `n` outcomes drawn, each weighted by its share of the draws: the mean of the draws, and
    /// its variance from their spread (the sample variance over `n`), plus their own. The
    /// spread counts two more draws, one worth 0 and one worth 1 (as the "plus two" interval
    /// of a proportion does), so draws that all came out alike still leave a margin.
    fn sampled(&self, n: u32) -> Est {
        let n = n as f64;
        let mean = self.odds;
        let padded = (n * mean + 1.0) / (n + 2.0);
        let squares: f64 = self
            .terms
            .iter()
            .map(|(w, v)| w * n * (v - padded) * (v - padded))
            .sum::<f64>()
            + padded * padded
            + (1.0 - padded) * (1.0 - padded);
        let spread = squares / (n + 1.0) / n;
        Est {
            odds: at_most_1(mean),
            var: self.var + spread,
            sampled: true,
        }
    }
}

/// The best answer to a choice and the session after it, as the line tree follows it.
type Picked<'s> = (Vec<Pick>, Session<'s>);

/// The best command at a position, as the line tree follows it.
struct Chosen<'s> {
    command: Command,
    next: Session<'s>,
    asleep: Vec<Command>,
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
    // With no Active yet (the setup), the first Basic played becomes the Active: the order
    // matters.
    if state.players[player as usize].active.is_none() {
        return false;
    }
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

/// The answers to the opponent's choice, each with its chance: the player doesn't choose for
/// them (no clairvoyance either way), so every answer is equally likely (owner, 2026-12-01).
fn their_answers(choice: &Choice) -> Result<Vec<(Vec<Pick>, f64)>, SolveError> {
    let answers = pick_sets(&choice.options, choice.min, choice.max);
    if answers.is_empty() {
        return Err(SolveError::OpponentsChoice);
    }
    let p = 1.0 / answers.len() as f64;
    Ok(answers.into_iter().map(|picks| (picks, p)).collect())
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

/// `x`, or 1 when it's above (a sum of chances a rounding error over). Unlike `f64::min`, an
/// unknown value (NaN, `split.rs`) stays unknown.
fn at_most_1(x: f64) -> f64 {
    if x > 1.0 { 1.0 } else { x }
}

/// n choose k.
fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// Draw `j` of a sampled chance step (`Search::chance_outcomes`), its `tries`th try (the
/// opening hand tries until it has a Basic Pokémon), from the turn's seed `step`.
///
/// The player's cards in the order fixed in advance for draw `j`: each copy of a print gets
/// two numbers from the seed, its print and which copy it is. Where it lies (`m`): the prizes
/// are the copies of the pool with the lowest, and a deck whose contents the player doesn't
/// know holds the cards known there and the maybe copies with the highest. Its place in the
/// deck (`o`): a draw takes the deck's cards with the lowest. So the lines of a decision
/// that reach a draw from decks that differ by a few cards (a card benched or discarded
/// first, the prizes found by a search or not) mostly see the same cards. A coin flip from
/// the draw's seed.
fn draw_in_order(chance: &Chance, step: u64, j: u32, tries: u32) -> Outcome {
    let seed = format!("{j}|{tries}").bytes().fold(step, fnv);
    let number = |what: &str, print: &str, k: u32| {
        Rng::new(format!("{what}|{print}|{k}").bytes().fold(seed, fnv)).next_u64()
    };
    let lowest = |mut cards: Vec<(u64, Print)>, count: u32| {
        cards.sort_unstable();
        cards
            .into_iter()
            .take(count as usize)
            .map(|(_, p)| p)
            .collect::<Vec<_>>()
    };
    match &chance.kind {
        ChanceKind::CoinFlip => chance.draw(&mut Rng::new(seed)),
        ChanceKind::Prizes { count, .. } => {
            let counts = prized_in_order(chance, *count, &number);
            let prized = chance
                .pool
                .iter()
                .zip(counts)
                .flat_map(|((print, _), k)| std::iter::repeat_n(print.clone(), k as usize))
                .collect();
            Outcome::Cards(prized)
        }
        ChanceKind::Cards { count, .. } => {
            // The deck: the pool less the prizes. Of each print, the copies that can't be
            // prizes come first, then the ones that may be, numbered as `prized_in_order` does.
            let (prized, room) = match &chance.unknown {
                None => (vec![0; chance.pool.len()], vec![0; chance.pool.len()]),
                Some(unknown) => (
                    prized_in_order(chance, unknown.prizes, &number),
                    chance.prize_room(),
                ),
            };
            let mut deck: Vec<(u64, Print)> = Vec::new();
            for (i, (print, n)) in chance.pool.iter().enumerate() {
                let known = n - room[i];
                deck.extend((0..known).map(|k| (number("o", print, k), print.clone())));
                let mut maybe: Vec<(u64, u32)> = (0..room[i]).map(|k| (number("m", print, k), k)).collect();
                maybe.sort_unstable();
                for (_, k) in maybe.into_iter().skip(prized[i] as usize) {
                    deck.push((number("o", print, known + k), print.clone()));
                }
            }
            Outcome::Cards(lowest(deck, *count))
        }
    }
}

/// The prizes for `draw_in_order`, as how many of each pool entry: of the copies that may be
/// prizes (`Chance::prize_room`), those with the lowest numbers; with uneven weights, tried
/// again with new numbers until `Chance::prize_acceptance` takes them.
fn prized_in_order(chance: &Chance, count: u32, number: &dyn Fn(&str, &str, u32) -> u64) -> Vec<u32> {
    let room = chance.prize_room();
    let mut counts = vec![0; chance.pool.len()];
    for t in 0..1000 {
        let m = if t == 0 { "m".to_string() } else { format!("m{t}") };
        let mut cards: Vec<(u64, usize)> = chance
            .pool
            .iter()
            .enumerate()
            .flat_map(|(i, (print, _))| (0..room[i]).map(move |k| (i, print, k)))
            .map(|(i, print, k)| (number(&m, print, k), i))
            .collect();
        cards.sort_unstable();
        counts = vec![0; chance.pool.len()];
        for (_, i) in cards.into_iter().take(count as usize) {
            counts[i] += 1;
        }
        let u = (number(&format!("a{t}"), "", 0) >> 11) as f64 / (1u64 << 53) as f64;
        if u < chance.prize_acceptance(&counts) {
            break;
        }
    }
    counts
}

/// A seed from the inputs, so a rerun on the same inputs is the same run.
fn seed(record: &Record, node: Option<usize>, goal: &Goal) -> u64 {
    let goal = serde_json::to_string(goal).expect("a goal serializes");
    let node = format!("{node:?}");
    // FNV-1a.
    [record.to_json().as_bytes(), node.as_bytes(), goal.as_bytes()]
        .into_iter()
        .flatten()
        .fold(0xcbf2_9ce4_8422_2325, |h: u64, b| fnv(h, *b))
}

/// One byte into an FNV-1a hash.
fn fnv(h: u64, b: u8) -> u64 {
    (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
}
