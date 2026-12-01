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
//! outcomes with a way to the goal carry their line; the rest of the first `Expand::listed`
//! carry only their chance and odds (`line_tree_from` expands one when asked); outcomes past
//! those are summed into `others`, and outcomes with no way to the goal into `no_way`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Goal, Horizon, Opened, Search, SearchStats, SolveError, SpeedUps, open};
use crate::card_data::Cards;
use crate::engine::{ChanceKind, Command, Outcome, Pause, Pick, Session};
use crate::game::Record;
use crate::game::record::Node;

/// The answer from a node, with its line tree.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum GoalAnswer {
    /// The goal holds at the node: no search, no tree.
    AlreadyTrue,
    /// How often the best line reaches the goal, 0 to 1, and the tree of lines.
    Odds { odds: f64, tree: Box<LineTree> },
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
    /// A chance step: its outcomes, likeliest first. The chances of `outcomes`, `others` and
    /// `no_way` sum to 1, and `odds` is their odds weighted by chance.
    #[serde(rename_all = "camelCase")]
    Chance {
        odds: f64,
        kind: ChanceStep,
        outcomes: Vec<ChanceBranch>,
        others: Option<Others>,
        no_way: Option<Others>,
    },
    /// The goal's check (the player attacks or ends the turn, or the horizon's turn is over),
    /// or a position with no way left to the goal: the line ends here.
    End { reached: bool },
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
}

/// One outcome of a chance step.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChanceBranch {
    /// The outcome as called: cards by print in the order they're dealt, or a coin.
    pub outcome: Outcome,
    pub chance: f64,
    /// The odds after it.
    pub odds: f64,
    /// The record nodes it finished.
    pub nodes: Vec<Node>,
    /// The line from there; `None` when it isn't expanded (`line_tree_from` expands it).
    pub next: Option<Box<LineStep>>,
}

/// Outcomes of a chance step summed together.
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
    /// Outcomes with a way to the goal that carry their line.
    pub lines: usize,
    /// Outcomes with a way to the goal listed (with or without their line).
    pub listed: usize,
}

impl Expand {
    /// What the Analysis tab shows: the top 4 outcomes' lines, more of them listed.
    pub const SHOWN: Expand = Expand { lines: 4, listed: 20 };
    /// Every outcome with its line.
    pub const ALL: Expand = Expand {
        lines: usize::MAX,
        listed: usize::MAX,
    };
}

/// The odds of reaching `goal` from `node` of `record` by `horizon`, with the line tree.
pub fn line_tree(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
) -> Result<GoalAnswer, SolveError> {
    line_tree_with(cards, record, node, goal, horizon, SpeedUps::ALL, Expand::SHOWN).map(|(a, _)| a)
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
    let (search, s) = match open(cards, record, node, goal, horizon, speed_ups, u64::MAX)? {
        Opened::AlreadyTrue => return Ok((GoalAnswer::AlreadyTrue, SearchStats::default())),
        Opened::Search(search, s) => (search, s),
    };
    let root = search.line(&s, &[], expand)?;
    let tree = LineTree {
        record: s.record().clone(),
        node,
        root,
    };
    Ok((
        GoalAnswer::Odds {
            odds: tree.root.odds(),
            tree: Box::new(tree),
        },
        search.stats(),
    ))
}

/// The line tree from the position a line's `moves` reach from `node` (a chance outcome the
/// tree listed without its line). Its `nodes` follow the moves' nodes.
pub fn line_tree_from(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    moves: &[Move],
    expand: Expand,
) -> Result<LineStep, SolveError> {
    let (search, mut s) = match open(cards, record, node, goal, horizon, SpeedUps::ALL, u64::MAX)? {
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
            | LineStep::Chance { odds, .. } => *odds,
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
    fn line(&self, s: &Session, asleep: &[Command], expand: Expand) -> Result<LineStep, SolveError> {
        let end = |reached| Ok(LineStep::End { reached });
        if s.state().turn > self.last_turn {
            return end(self.holds(s));
        }
        let written = s.record().nodes.len();
        let nodes = |next: &Session| next.record().nodes[written..].to_vec();
        match s.pause() {
            Pause::Commands(player) if *player == self.player => {
                let (odds, chosen) = self.best_command(s, asleep)?;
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
                let (odds, chosen) = self.best_picks(s, choice)?;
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
            Pause::Choice(_) => Err(SolveError::OpponentsChoice),
            Pause::Chance(chance) => {
                let kind = match chance.kind {
                    ChanceKind::Cards { .. } => ChanceStep::Draw,
                    ChanceKind::Prizes { .. } => ChanceStep::Prizes,
                    ChanceKind::CoinFlip => ChanceStep::CoinFlip,
                };
                let after = |outcome: &Outcome| {
                    let mut next = s.clone();
                    next.call(outcome.clone()).expect("a possible outcome");
                    next
                };
                let mut all = Vec::new();
                for (outcome, chance) in self.outcomes(s, chance) {
                    let odds = self.value(&after(&outcome), &[])?;
                    all.push((outcome, chance, odds));
                }
                let odds: f64 = all.iter().map(|(_, p, v)| p * v).sum::<f64>().min(1.0);
                if odds == 0.0 {
                    return end(false);
                }
                // Likeliest first; between equally likely ones, the better first.
                all.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.total_cmp(&a.2)));
                let (some_way, no_way): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, _, v)| *v > 0.0);
                let mut outcomes = Vec::new();
                let mut others = Vec::new();
                for (i, (outcome, chance, odds)) in some_way.into_iter().enumerate() {
                    if i >= expand.listed {
                        others.push((outcome, chance, odds));
                        continue;
                    }
                    let next = after(&outcome);
                    let line = if i < expand.lines {
                        Some(Box::new(self.line(&next, &[], expand)?))
                    } else {
                        None
                    };
                    outcomes.push(ChanceBranch {
                        nodes: nodes(&next),
                        outcome,
                        chance,
                        odds,
                        next: line,
                    });
                }
                Ok(LineStep::Chance {
                    odds,
                    kind,
                    outcomes,
                    others: summed(&others),
                    no_way: summed(&no_way),
                })
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
        }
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
