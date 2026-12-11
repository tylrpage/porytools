//! The line tree (`docs/solver.md`, "The line tree"): the answer's best command at each of the
//! player's decisions, branching at each chance step into its outcomes.
//!
//! It is read off the search itself: at each decision the tree takes the command or answer
//! the search found best there (`Search::best_command`, `Search::best_picks`), and each odds is
//! the search's value, with the same speed-ups and the same transposition table. Following the
//! best option is exact even where the search pruned: the root's value is exact, a value is
//! never more than a position's true odds, and the best option's value equals its parent's,
//! so along the tree every value is the true one.
//!
//! What the speed-ups merge shows as one concrete, legal option: copies collapsed and alike
//! cards keep the first command or answer of their class, and a chance's alike outcomes are
//! one outcome (the first of them) with the sum of their chances. A position reached again
//! by transposition is expanded again in each place, so every step's command names the cards
//! of its own line, and each path can be written as a branch of the record.
//!
//! Size: a chance step lists its outcomes likeliest first. The first `Expand::lines` of the
//! outcomes with a way to the goal carry their line; the rest carry only their chance and odds
//! (`line_tree_from` expands one when asked); outcomes with no way to the goal are summed into
//! `no_way`. Nothing else is summed (M6b 21: the "N others" step is gone).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::outs::Outs;
use super::report::{Annex, DrawReport, SolverReport};
use super::{
    Goal, Going, Horizon, Opened, Search, SearchStats, SolveError, SpeedUps, at_most_1, open, their_answers,
};
use crate::card_data::Cards;
use crate::engine::{ChanceKind, Command, Outcome, Pause, Pick, Session};
use crate::game::record::Node;
use crate::game::{Print, Record};

/// The answer from a node, with its line tree. Made once per answer, so its size doesn't
/// matter.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
#[allow(clippy::large_enum_variant)]
pub enum GoalAnswer {
    /// The goal holds at the node: no search, no tree.
    AlreadyTrue,
    /// How often the best line reaches the goal, 0 to 1, and the tree of lines.
    Odds {
        odds: f64,
        tree: Box<LineTree>,
        /// The goal's outs at the node (`outs.rs`).
        #[serde(default)]
        outs: Outs,
        /// Prints of the decklist with a card file whose effect no line rule classifies: never
        /// played by the solver (`docs/solver.md`, "Outs"). Empty from the reference search.
        #[serde(default, rename = "notConsidered")]
        not_considered: Vec<Print>,
        /// The lines dropped because the engine refused one of their steps (ADR 0007): the
        /// odds may be low. Empty from the reference search.
        #[serde(default)]
        skipped: Vec<Skip>,
        /// The solver section of a report (`report.rs`): each draw's groups and their sources.
        /// Empty from the reference search.
        #[serde(default)]
        solver: SolverReport,
        /// For a 0% answer because the goal has no way left this turn, the pieces to name on the
        /// page's line (`docs/solver.md`, "Pieces and ways" and "Several board parts in one
        /// `and`", "No way"). One piece: it has no way by itself (M6b 08). Several, in the
        /// goal's order: each has a way alone and together they have none (M6b 35: "No way to
        /// get all of these this turn: 1 more Energy onto Mega Lucario ex, 1 more Energy onto
        /// Riolu"). Empty for a 0% with a way left.
        #[serde(default, rename = "noWay")]
        no_way: Vec<NoWay>,
    },
}

/// A piece of the goal with no way left this turn (M6b 08; In hand, M6b 22): the goal's answer
/// is 0% at once ("No way to get 2 more Energy onto Mega Lucario ex this turn", "No way to get
/// Solrock into your hand this turn").
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoWay {
    /// The card the piece is for: the Pokémon the goal names (its top card's name), or an In
    /// play or In hand part's cards ("Riolu or Solrock").
    pub name: String,
    /// The goal part the piece is for: its index among the goal's parts in order, `and`s and
    /// `or`s flattened depth first (`Goal::part_count`). The page words an In play or In hand
    /// piece as the goal words that part ("3 Basic Pokémon onto the Bench", M6b 45).
    pub part: u32,
    pub piece: Piece,
}

/// A piece of a goal (`docs/solver.md`, "Pieces and ways"). "Nothing stops it" comes with its
/// ticket.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "piece")]
#[ts(export)]
pub enum Piece {
    /// `count` Pokémon in play (an In play part's number, 1 for the rest): in play already, or a
    /// way to put each there this turn (benched, evolved, Rare Candy). Named, `count` is how
    /// many are missing: the part's number less the Pokémon in play that count for it, each
    /// part counted on its own as the goal check counts it; `more` when some already count
    /// ("2 more Dreepy", M6b 45).
    InPlay { count: u32, more: bool },
    /// The Pokémon in the Active Spot.
    Active,
    /// `units` more units of Energy on the Pokémon for the attack's cost.
    Energy { units: u32 },
    /// `count` cards in the hand (an In hand part).
    InHand { count: u32 },
}

/// A skipped line (ADR 0007): the card whose step the engine refused, the step, and the
/// engine's reason.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Skip {
    pub card: String,
    pub step: String,
    pub reason: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineTree {
    /// The record the lines are written on: the record as the player knew it at the node, cut
    /// there. A line is this record with the `nodes` of each step along its path after it.
    pub record: Record,
    /// The node analysed (`None`: the start), the last node of `record`.
    pub node: Option<usize>,
    pub root: LineStep,
}

/// One step of a line, from the position before it.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "step")]
#[ts(export)]
pub enum LineStep {
    /// The player's best command here. `nodes`: the record nodes it finished (none while its
    /// action waits for a choice or chance).
    Command {
        odds: f64,
        command: Command,
        nodes: Vec<Node>,
        next: Box<LineStep>,
    },
    /// The player's best answer to the choice they're asked here.
    Choice {
        odds: f64,
        picks: Vec<Pick>,
        nodes: Vec<Node>,
        next: Box<LineStep>,
    },
    /// A chance step: its outcomes, likeliest first. The chances of `outcomes` and `no_way` sum
    /// to 1, and `odds` is their odds weighted by chance.
    ///
    #[serde(rename_all = "camelCase")]
    Chance {
        odds: f64,
        kind: ChanceStep,
        outcomes: Vec<ChanceBranch>,
        no_way: Option<Others>,
        /// The line rules' report of the draw, until `report::take_draws` moves it into the
        /// answer's solver section. Never serialized.
        #[serde(skip)]
        #[ts(skip)]
        report: Annex<DrawReport>,
    },
    /// A decision where the line rules offered options (M6a 07): each with its line and odds,
    /// the best first; `odds` is the best's.
    Options { odds: f64, options: Vec<LineOption> },
    /// The goal's check (the player attacks or ends the turn, or the horizon's turn is over),
    /// or a position with no way left to the goal: the line ends here.
    End { reached: bool },
}

/// One option at a decision: what it plays, its odds and its line (which starts with that
/// play, except for a search kept).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineOption {
    pub play: OptionPlay,
    /// The card it plays, uses, takes or keeps.
    pub print: Print,
    pub odds: f64,
    /// How many steps at the start of `line` are the option's own: the plays made only because
    /// it was picked, up to where its line rejoins another option's (a command both play), or
    /// its next decision or draw. The rest is the line after the choice.
    pub steps: u32,
    /// The Pokémon its play is onto or from, named only when options that read alike
    /// collapsed into this one and their odds differed (#69): which copy is best.
    pub target: Option<OptionTarget>,
    pub line: Box<LineStep>,
}

/// The Pokémon in play an option's play is onto or from: its top card and where it is.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptionTarget {
    pub print: Print,
    pub slot: Slot,
}

/// A place in play: the Active Spot, or a Bench position counted from 1.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Slot {
    Active,
    Bench(u8),
}

/// What an option does, for its picker's name.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OptionPlay {
    /// Plays the card from the hand.
    Play,
    /// Benches the Basic.
    Bench,
    /// Uses the Pokémon's Ability.
    UseAbility,
    /// Takes the card with the search being answered.
    Take,
    /// Takes nothing with the search being answered, so a later search of the same deck can
    /// take the cards left (`print` empty).
    TakeNothing,
    /// Keeps the search in the hand for the Supporter's shuffle (rule 3).
    Keep,
    /// Keeps the drawing Ability for after the Supporter's draw (M6a 11).
    KeepAbility,
    /// Attaches the Energy from the hand (its attach trigger draws: Enriching Energy).
    Attach,
    /// Keeps the drawing Energy for after the Supporter's draw.
    KeepAttach,
    /// Retreats the Active into the Benched Pokémon (`print`: its top card), toward a Can
    /// attack goal (M6b 08).
    Retreat,
}

/// What a chance step is.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChanceStep {
    /// Cards from the top of the player's deck (the draw for turn, or a card's draw).
    Draw,
    /// Which of the player's unseen cards are their prizes, at their first deck search.
    Prizes,
    CoinFlip,
    /// The opponent's choice: the player doesn't make it for them, so each answer is equally
    /// likely.
    OpponentsChoice,
}

/// One outcome of a chance step.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChanceBranch {
    /// The outcome as called: cards by print in the order they're dealt, or a coin. For the
    /// opponent's choice, the cards they picked, by print.
    pub outcome: Outcome,
    /// For the opponent's choice: their answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picks: Option<Vec<Pick>>,
    pub chance: f64,
    /// The odds after it.
    pub odds: f64,
    /// The record nodes it finished.
    pub nodes: Vec<Node>,
    /// The line from there; `None` when it isn't expanded (`line_tree_from` expands it).
    pub next: Option<Box<LineStep>>,
    /// For a draw group of the line rules: what it drew, by its outs. Empty: no out. The
    /// outcome is one example hand of the group (of the likeliest when several are shown as
    /// one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub group: Option<Vec<GroupCards>>,
    /// For a draw group: the prints of its example hand that its name counts (the goal
    /// cards, searches and outs), so the page can mark them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub named: Option<Vec<Print>>,
    /// How many draw groups it shows as one (`None`: one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub groups: Option<u32>,
    /// For a draw group: how many of the cards it drew its line plays to thin the deck before
    /// the next draw (`None`: none), which tells apart groups with the same outs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub thinning: Option<u32>,
}

/// Cards a draw group drew (M6a 07): how many, of which cards.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupCards {
    /// Exactly this many, or for a group that reaches by its searches alone (covered), at least.
    pub count: u32,
    /// The cards counted together: one card's prints, or a goal part's.
    pub prints: Vec<Print>,
    /// Searches that find one of `prints` (interchangeable ones counted together), not the
    /// cards themselves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
    /// Any one of `prints`' cards (entries that differ only by which goal card was drawn,
    /// shown as one: "Riolu or Solrock").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_of: bool,
    /// Thinnable cards drawn, no out: named because the draw kept apart how many stay in the
    /// deck for a thin later this turn ("Hariyama drawn", #81).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thinnable: bool,
}

/// A chance step's outcomes with no way to the goal, summed together.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Others {
    pub count: u32,
    pub chance: f64,
    /// The odds after them, weighted by chance.
    pub odds: f64,
}

/// A step of a line, as `line_tree_from` follows it.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "move")]
#[ts(export)]
pub enum Move {
    Command { command: Command },
    Choice { picks: Vec<Pick> },
    Chance { outcome: Outcome },
}

/// How much of a chance step's outcomes the tree writes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expand {
    /// Outcomes with a way to the goal that carry their line; the rest are listed without.
    pub lines: usize,
}

impl Expand {
    /// What the Analysis tab shows: the top 4 outcomes' lines.
    pub const SHOWN: Expand = Expand { lines: 4 };
    /// Every outcome with its line.
    pub const ALL: Expand = Expand { lines: usize::MAX };
}

/// The odds of reaching `goal` from `node` of `record` by `horizon`, with the line tree.
pub fn line_tree(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
) -> Result<GoalAnswer, SolveError> {
    line_tree_going(cards, record, node, goal, horizon, None)
}

/// As `line_tree`, going first or second for a setup horizon whose record doesn't say who
/// goes first (node 0 of a new game).
pub fn line_tree_going(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    going: Option<Going>,
) -> Result<GoalAnswer, SolveError> {
    line_tree_going_with(
        cards,
        record,
        node,
        goal,
        horizon,
        going,
        SpeedUps::ALL,
        Expand::SHOWN,
    )
    .map(|(a, _)| a)
}

/// As `line_tree`, with the speed-ups and the expansion chosen, and what the search did.
pub fn line_tree_with(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    speed_ups: SpeedUps,
    expand: Expand,
) -> Result<(GoalAnswer, SearchStats), SolveError> {
    line_tree_going_with(cards, record, node, goal, horizon, None, speed_ups, expand)
}

/// As `line_tree_with`, going first or second (`line_tree_going`).
#[allow(clippy::too_many_arguments)]
pub fn line_tree_going_with(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    going: Option<Going>,
    speed_ups: SpeedUps,
    expand: Expand,
) -> Result<(GoalAnswer, SearchStats), SolveError> {
    let q = Question {
        cards,
        record,
        node,
        goal,
        horizon,
        going,
        speed_ups,
        expand,
        thinning: Thinning::All,
    };
    answer(&q, u64::MAX)
}

/// The thinning option (`docs/solver.md`, "The thinning option"): how much thinning the line
/// rules try, set for a whole analysis. A level only drops lines, so its odds are exact for the
/// lines it proposes and never above the level before it.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Thinning {
    /// Every thinning line: rule 5's thinning search, the harmless plays before a shuffle.
    #[default]
    All,
    /// No thinning search: rule 5's thin is not proposed, and draws keep no thinnable class
    /// apart. The site's default.
    NoSearches,
    /// As `NoSearches`, and no harmless play before a shuffle-and-draw Supporter, so draws keep
    /// no playable kind apart either.
    None,
}

impl Thinning {
    /// Whether rule 5's thinning search is proposed and thinnable classes are kept apart.
    pub fn searches(self) -> bool {
        self == Thinning::All
    }

    /// Whether harmless plays are made before a shuffle and playable kinds kept apart.
    pub fn harmless_plays(self) -> bool {
        self != Thinning::None
    }
}

/// What is asked: the goal from a node, as for `line_tree_going_with`.
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub cards: &'a Cards,
    pub record: &'a Record,
    pub node: Option<usize>,
    pub goal: &'a Goal,
    pub horizon: Horizon,
    pub going: Option<Going>,
    pub speed_ups: SpeedUps,
    pub expand: Expand,
    /// How much thinning the line rules try (the reference search tries every line).
    pub thinning: Thinning,
}

/// One try at a question within a position cap (`attempt`): the answer, or too big.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Attempt {
    Answer {
        answer: GoalAnswer,
        #[ts(type = "number")]
        positions: u64,
    },
    /// Past the position cap: the solver section names the widest draw the line rules built
    /// (`SolverReport::too_big`; empty from the reference search).
    TooBig { solver: SolverReport },
    /// The line rules don't answer this goal or horizon yet (only from
    /// `rules::reported_attempt`, the site's call): the page says "Not available yet".
    NotAnsweredYet,
    /// The run failed (only from `rules::reported_attempt`, the site's call): the error's
    /// message and the solver section where it was raised.
    Failed { message: String, solver: SolverReport },
}

/// The question's answer in one search, giving up past `max_positions` (what the site runs,
/// one search a goal).
pub fn attempt(q: &Question, max_positions: u64) -> Result<Attempt, SolveError> {
    match answer(q, max_positions) {
        Ok((answer, stats)) => Ok(Attempt::Answer {
            answer,
            positions: stats.positions,
        }),
        Err(SolveError::TooBig) => Ok(Attempt::TooBig {
            solver: SolverReport::default(),
        }),
        Err(e) => Err(e),
    }
}

/// The answer to a question with its line tree, giving up (`TooBig`) past `max_positions`;
/// and what the search did.
pub fn answer(q: &Question, max_positions: u64) -> Result<(GoalAnswer, SearchStats), SolveError> {
    let (search, s) = match open(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        max_positions,
    )? {
        Opened::AlreadyTrue => return Ok((GoalAnswer::AlreadyTrue, SearchStats::default())),
        Opened::Search(search, s) => (search, s),
    };
    let root = search.line(&s, &[], q.expand)?;
    let outs = search.outs(&s);
    let tree = LineTree {
        record: s.record().clone(),
        node: q.node,
        root,
    };
    Ok((
        GoalAnswer::Odds {
            odds: tree.root.odds(),
            tree: Box::new(tree),
            outs,
            not_considered: Vec::new(),
            skipped: Vec::new(),
            solver: SolverReport::default(),
            no_way: Vec::new(),
        },
        search.stats(),
    ))
}

/// The line tree from the position a line's `moves` reach from `node` (a chance outcome the
/// tree listed without its line). Its `nodes` follow the moves' nodes. `going` as for
/// `line_tree_going`.
#[allow(clippy::too_many_arguments)]
pub fn line_tree_from(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    going: Option<Going>,
    moves: &[Move],
    expand: Expand,
) -> Result<LineStep, SolveError> {
    let (search, mut s) = match open(cards, record, node, goal, horizon, going, SpeedUps::ALL, u64::MAX)? {
        Opened::AlreadyTrue => return Ok(LineStep::End { reached: true }),
        Opened::Search(search, s) => (search, s),
    };
    for m in moves {
        let done = match m {
            Move::Command { command } => s.submit(command.clone()),
            Move::Choice { picks } => s.answer(picks),
            Move::Chance { outcome } => s.call(outcome.clone()),
        };
        done.map_err(|_| SolveError::NotALine)?;
    }
    search.line(&s, &[], expand)
}

impl LineStep {
    /// The odds from the position before this step.
    pub fn odds(&self) -> f64 {
        match self {
            LineStep::Command { odds, .. }
            | LineStep::Choice { odds, .. }
            | LineStep::Chance { odds, .. }
            | LineStep::Options { odds, .. } => *odds,
            LineStep::End { reached } => {
                if *reached {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

impl Search<'_> {
    /// The line tree from this position. `asleep` as for `value`: the search's own, so each
    /// value here is the one the search worked out.
    pub(super) fn line(
        &self,
        s: &Session,
        asleep: &[Command],
        expand: Expand,
    ) -> Result<LineStep, SolveError> {
        let end = |reached| Ok(LineStep::End { reached });
        if s.state().turn > self.last_turn {
            return end(self.holds(s));
        }
        let written = s.record().nodes.len();
        let nodes = |next: &Session| next.record().nodes[written..].to_vec();
        match s.pause() {
            Pause::Commands(player) if *player == self.player => {
                let (best, chosen) = self.best_command(s, asleep, self.ceiling_here(s))?;
                let odds = best;
                match chosen {
                    Some(chosen) => Ok(LineStep::Command {
                        odds,
                        nodes: nodes(&chosen.next),
                        next: Box::new(self.line(&chosen.next, &chosen.asleep, expand)?),
                        command: chosen.command,
                    }),
                    // Checking the goal now is the best: it holds, or nothing gets there.
                    None => end(odds == 1.0),
                }
            }
            Pause::Commands(_) => end(self.holds(s)),
            Pause::Ended => end(false),
            Pause::Choice(choice) if choice.player == self.player => {
                let (best, chosen) = self.best_picks(s, choice)?;
                let odds = best;
                match chosen {
                    Some((picks, next)) => Ok(LineStep::Choice {
                        odds,
                        nodes: nodes(&next),
                        next: Box::new(self.line(&next, &[], expand)?),
                        picks,
                    }),
                    None => end(false),
                }
            }
            Pause::Choice(choice) => {
                let mut branches = Vec::new();
                for (picks, p) in their_answers(choice)? {
                    // The cards they picked, named by print.
                    let prints = picks
                        .iter()
                        .filter_map(|pick| match pick {
                            Pick::Card(id) => s.state().print_of(*id).map(str::to_string),
                            Pick::Print(print) => Some(print.clone()),
                            _ => None,
                        })
                        .collect();
                    branches.push((Outcome::Cards(prints), Some(picks), p));
                }
                self.chance_step(s, ChanceStep::OpponentsChoice, branches, &nodes, expand)
            }
            Pause::Chance(chance) => {
                let kind = match chance.kind {
                    ChanceKind::Cards { .. } => ChanceStep::Draw,
                    ChanceKind::Prizes { .. } => ChanceStep::Prizes,
                    ChanceKind::CoinFlip => ChanceStep::CoinFlip,
                    ChanceKind::TakePrizes { .. } => unreachable!("the solver takes prizes unseen"),
                };
                let outcomes = self.chance_outcomes(s, chance)?;
                let branches = outcomes
                    .into_iter()
                    .map(|(outcome, p)| (outcome, None, p))
                    .collect();
                self.chance_step(s, kind, branches, &nodes, expand)
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
        }
    }
}

/// A chance step's branch before it's written: the outcome, the opponent's answer if it's
/// their choice (then it's answered, else the outcome is called), and its chance.
type Branch = (Outcome, Option<Vec<Pick>>, f64);

impl Search<'_> {
    /// A chance step (or the opponent's choice) from its branches: outcomes likeliest first,
    /// the first ones with their lines.
    fn chance_step(
        &self,
        s: &Session,
        kind: ChanceStep,
        branches: Vec<Branch>,
        nodes: &dyn Fn(&Session) -> Vec<Node>,
        expand: Expand,
    ) -> Result<LineStep, SolveError> {
        let after = |outcome: &Outcome, picks: &Option<Vec<Pick>>| {
            let mut next = s.clone();
            match picks {
                Some(picks) => next.answer(picks).expect("an allowed answer"),
                None => next.call(outcome.clone()).expect("a possible outcome"),
            }
            next
        };
        let mut all = Vec::new();
        for (outcome, picks, chance) in branches {
            let next = after(&outcome, &picks);
            let odds = self.value(&next, &[])?;
            all.push((outcome, picks, chance, odds));
        }
        let odds = at_most_1(all.iter().map(|(_, _, p, v)| p * v).sum::<f64>());
        if odds == 0.0 {
            return Ok(LineStep::End { reached: false });
        }
        // Likeliest first; between equally likely ones, the better first.
        all.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.3.total_cmp(&a.3)));
        let (some_way, no_way): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, _, _, v)| *v > 0.0);
        let mut outcomes = Vec::new();
        for (i, (outcome, picks, chance, odds)) in some_way.into_iter().enumerate() {
            let next = after(&outcome, &picks);
            let line = if i < expand.lines {
                Some(Box::new(self.line(&next, &[], expand)?))
            } else {
                None
            };
            outcomes.push(ChanceBranch {
                nodes: nodes(&next),
                outcome,
                picks,
                chance,
                odds,
                next: line,
                group: None,
                named: None,
                groups: None,
                thinning: None,
            });
        }
        let no_way: Vec<_> = no_way.into_iter().map(|(o, _, p, v)| (o, p, v)).collect();
        Ok(LineStep::Chance {
            odds,
            kind,
            outcomes,
            no_way: summed(&no_way),
            report: Annex::default(),
        })
    }
}

fn summed(outcomes: &[(Outcome, f64, f64)]) -> Option<Others> {
    if outcomes.is_empty() {
        return None;
    }
    let chance: f64 = outcomes.iter().map(|(_, p, _)| p).sum();
    let weighted: f64 = outcomes.iter().map(|(_, p, v)| p * v).sum();
    Some(Others {
        count: outcomes.len() as u32,
        chance,
        odds: if chance > 0.0 { weighted / chance } else { 0.0 },
    })
}
