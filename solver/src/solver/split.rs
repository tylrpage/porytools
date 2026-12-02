//! The search split across workers (`docs/solver.md`, "Many workers"): the positions a few
//! moves from the node (its first decisions and chance outcomes) are **subproblems** that
//! workers solve on their own, and the page combines their answers into the answer and line
//! tree of the whole.
//!
//! Three steps, each the search's own code:
//! - `split` walks the search from the node down to the subproblems' depth, noting each
//!   position there that searches (a command, a choice or a chance) as a `Leaf`: the moves
//!   from the node and what sleeps there by order pruning. The transposition table is off,
//!   and a subproblem counts 0 for now, so only a line sure to reach the goal without one
//!   ends a decision early, as it does in the whole search.
//! - `solve_leaf` plays the moves from the node and searches the leaf: its odds, and its line
//!   tree as the whole search would write it there.
//! - `combine` walks the search from the node again, taking each subproblem's answer where it
//!   reaches it: the same best option at each decision (the first in the same order), the
//!   same chances and sums at each chance step, the same tree. On the answers so far, it
//!   says instead which subproblems the answer may still need (`Combined::Needs`), so the
//!   page never solves one the whole search wouldn't have searched.
//!
//! Exactly the same answer: each subproblem's odds are its position's exact odds, as the
//! whole search's are (`mod.rs`, `value`). A worker searches its subproblem with a table of
//! its own where the whole search shares one, so a value can come from a position of the
//! same key and add up its chances in another order; the tests check the answers are equal
//! to the last bit, and any difference would be a rounding error (below 1e-12).

use std::cell::RefCell;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::key::Key;
use super::line::{GoalAnswer, LineStep, LineTree, Move};
use super::{
    Est, Expand, Goal, Going, Horizon, Opened, Sampling, Search, SearchStats, SolveError, SpeedUps, open,
};
use crate::card_data::Cards;
use crate::engine::{Chance, ChanceKind, Command, Pause, Session};
use crate::game::Record;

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
    /// Big chance steps sampled (an estimate), or `None` for the exact search.
    pub sampling: Option<Sampling>,
}

/// A question split into subproblems.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Split {
    /// The goal holds at the node: no search.
    AlreadyTrue,
    /// The subproblems `depth` moves from the node.
    Leaves { depth: u32, leaves: Vec<Leaf> },
}

/// One subproblem: the position the moves reach from the node.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Leaf {
    pub moves: Vec<Move>,
    /// The commands order pruning skips there (`Search::value`).
    pub asleep: Vec<Command>,
}

/// A subproblem's answer.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum LeafAnswer {
    /// Its odds, its line tree, and the positions its search visited. For an estimate, its
    /// variance (0 when exact) and whether anything in it was sampled.
    Solved {
        odds: f64,
        line: Box<LineStep>,
        #[ts(type = "number")]
        positions: u64,
        #[serde(default)]
        var: f64,
        #[serde(default)]
        sampled: bool,
    },
    /// Its search stopped: the whole answer fails the same way if the combined search needs
    /// it. `tooBig`: past its position cap.
    #[serde(rename_all = "camelCase")]
    Failed { error: String, too_big: bool },
}

/// The deepest split tried, and the most subproblems it makes.
const MOST_DEPTH: usize = 8;
const MOST_LEAVES: usize = 4096;

/// Where the walk is in a split (`Search::frontier`).
pub(super) struct Frontier {
    /// The subproblems' depth: moves from the node.
    depth: usize,
    mode: Mode,
}

enum Mode {
    /// `split`: the subproblems found so far.
    Plan(Vec<Leaf>),
    /// `combine`: each subproblem's place in the split, by its moves as JSON; their answers
    /// so far; and the ones without an answer the walk reached.
    Combine {
        places: HashMap<String, usize>,
        answers: Vec<Option<LeafAnswer>>,
        needed: Vec<usize>,
    },
}

/// What `combine` makes of the answers so far.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum Combined {
    /// Every subproblem the answer needs has its answer.
    Answer { answer: GoalAnswer },
    /// The subproblems (by their place in the split) the answer may still need: the others
    /// can't change it any more, so they needn't be solved.
    Needs { leaves: Vec<u32> },
}

/// The question split into the fewest subproblems that are at least `target`, as far as the
/// search has them within the deepest split tried (and no more than the most allowed).
pub fn split(q: &Question, target: usize) -> Result<Split, SolveError> {
    let (search, s) = match opened(q, u64::MAX)? {
        Opened::AlreadyTrue => return Ok(Split::AlreadyTrue),
        Opened::Search(search, s) => (search, s),
    };
    let mut depth = 0;
    let mut leaves = plan(&search, &s, 0)?;
    while leaves.len() < target && depth < MOST_DEPTH {
        // Past the most subproblems allowed the walk stops (`TooBig`). And a subproblem
        // counts 0 in the walk, so the walk can reach a line the whole search never would
        // and stop there. Either way the shallower split stands.
        let Ok(deeper) = plan(&search, &s, depth + 1) else {
            break;
        };
        // Deeper than most lines go, fewer subproblems: the shallower split stands.
        if deeper.len() <= leaves.len() {
            break;
        }
        depth += 1;
        leaves = deeper;
    }
    Ok(Split::Leaves {
        depth: depth as u32,
        leaves,
    })
}

fn plan(search: &Search, s: &Session, depth: usize) -> Result<Vec<Leaf>, SolveError> {
    search.frontier.replace(Some(Frontier {
        depth,
        mode: Mode::Plan(Vec::new()),
    }));
    let done = search.value(s, &[]);
    let frontier = search.frontier.replace(None).expect("the frontier");
    done?;
    match frontier.mode {
        Mode::Plan(leaves) => Ok(leaves),
        Mode::Combine { .. } => unreachable!(),
    }
}

/// A subproblem's answer, giving up past `max_positions`. An error only when the question
/// or the leaf's moves don't open; a search that stops is a `Failed` answer.
///
/// A worker keeps its transposition table from one subproblem of a question to the next
/// (`KEPT`): every value stored there is its key's exact odds (or, sampling, its key's
/// estimate, which depends only on the position), whichever subproblem stored it, so the
/// answers are the same as with a table of its own each, with less searched again.
pub fn solve_leaf(q: &Question, leaf: &Leaf, max_positions: u64) -> Result<LeafAnswer, SolveError> {
    let (search, mut s) = match opened(q, max_positions)? {
        Opened::AlreadyTrue => return Err(SolveError::NotALine),
        Opened::Search(search, s) => (search, s),
    };
    for m in &leaf.moves {
        // Below a sampled step, as the whole search would be there.
        if let (Move::Chance { .. }, Pause::Chance(chance)) = (m, s.pause())
            && search.sampled_step(&s, chance)
        {
            search.sampled_depth.set(search.sampled_depth.get() + 1);
        }
        play(&mut s, m)?;
    }
    let asked = format!("{:?}|{:?}", q.speed_ups, q.sampling)
        .bytes()
        .fold(search.seed, super::fnv);
    KEPT.with(|kept| {
        if let Some(k) = kept.borrow_mut().take()
            && k.question == asked
            && search.keys.use_prints(k.prints)
        {
            search.table.replace(k.table);
        }
    });
    let solved = search
        .estimate(&s, &leaf.asleep)
        .and_then(|est| Ok((est, search.line(&s, &leaf.asleep, q.expand)?)));
    KEPT.with(|kept| {
        kept.replace(Some(Kept {
            question: asked,
            table: search.table.take(),
            prints: search.keys.take_prints(),
        }))
    });
    Ok(match solved {
        Ok((est, line)) => LeafAnswer::Solved {
            odds: est.odds,
            line: Box::new(line),
            positions: search.stats().positions,
            var: est.var,
            sampled: est.sampled,
        },
        Err(e) => LeafAnswer::Failed {
            error: e.to_string(),
            too_big: e == SolveError::TooBig,
        },
    })
}

/// A worker's transposition table kept from its last subproblem (`solve_leaf`): the question
/// it was for, and the numbers its keys name prints by.
struct Kept {
    question: u64,
    table: HashMap<Key, Est>,
    prints: HashMap<String, u32>,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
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
    TooBig,
}

/// The question's answer in one search, giving up past `max_positions` (the page's first
/// try, before it splits a search across workers, and its only one with one worker).
pub fn attempt(q: &Question, max_positions: u64) -> Result<Attempt, SolveError> {
    match super::line::answer(q, max_positions) {
        Ok((answer, stats)) => Ok(Attempt::Answer {
            answer,
            positions: stats.positions,
        }),
        Err(SolveError::TooBig) => Ok(Attempt::TooBig),
        Err(e) => Err(e),
    }
}

/// The answer from the subproblems' answers so far (`answers[i]` is `leaves[i]`'s, `None`
/// while it has none), as one search gives it; or the subproblems it may still need.
///
/// The walk takes an unanswered subproblem as unknown (NaN, which no comparison picks and
/// every sum keeps), so it reaches every subproblem the answer could need: a decision ends
/// early only on a line known to reach the goal for sure, as the whole search's does. That
/// is how the page stops solving subproblems the whole search would never have searched
/// (`docs/solver.md`, "Many workers"). A subproblem that stopped is an error only once no
/// unanswered one comes before it. Its positions count the subproblems' too.
pub fn combine(
    q: &Question,
    depth: u32,
    leaves: &[Leaf],
    answers: &[Option<LeafAnswer>],
) -> Result<(Combined, SearchStats), SolveError> {
    let (search, s) = match opened(q, u64::MAX)? {
        Opened::AlreadyTrue => {
            let answer = GoalAnswer::AlreadyTrue;
            return Ok((Combined::Answer { answer }, SearchStats::default()));
        }
        Opened::Search(search, s) => (search, s),
    };
    let places = leaves
        .iter()
        .enumerate()
        .map(|(i, leaf)| (key(&leaf.moves), i))
        .collect();
    search.frontier.replace(Some(Frontier {
        depth: depth as usize,
        mode: Mode::Combine {
            places,
            answers: answers.to_vec(),
            needed: Vec::new(),
        },
    }));
    // An estimate's margin is from the root's variance, which the tree doesn't keep.
    let est = q.sampling.map(|_| search.estimate(&s, &[]));
    let root = search.line(&s, &[], q.expand);
    let frontier = search.frontier.replace(None).expect("the frontier");
    let Mode::Combine { needed, .. } = frontier.mode else {
        unreachable!()
    };
    if !needed.is_empty() {
        let leaves = needed.into_iter().map(|i| i as u32).collect();
        return Ok((Combined::Needs { leaves }, search.stats()));
    }
    let root = root?;
    let margin = est.transpose()?.and_then(|est| est.margin());
    let mut stats = search.stats();
    stats.positions += answers
        .iter()
        .map(|a| match a {
            Some(LeafAnswer::Solved { positions, .. }) => *positions,
            _ => 0,
        })
        .sum::<u64>();
    let tree = LineTree {
        record: s.record().clone(),
        node: q.node,
        root,
    };
    let answer = GoalAnswer::Odds {
        odds: tree.root.odds(),
        tree: Box::new(tree),
        margin,
        outs: search.outs(&s),
    };
    Ok((Combined::Answer { answer }, stats))
}

/// The subproblems solved one after another by `solve`, as one worker would take them from
/// the page's queue: in order, asking `combine` again after each answer sure to reach the
/// goal (only those can make subproblems unneeded) and when none is left, until it has the
/// answer. With how many subproblems were solved.
pub fn solve_in_order(
    q: &Question,
    depth: u32,
    leaves: &[Leaf],
    mut solve: impl FnMut(&Leaf) -> Result<LeafAnswer, SolveError>,
) -> Result<(GoalAnswer, SearchStats, usize), SolveError> {
    let mut answers: Vec<Option<LeafAnswer>> = vec![None; leaves.len()];
    let mut needed = vec![true; leaves.len()];
    let mut solved = 0;
    loop {
        for i in 0..leaves.len() {
            if !needed[i] || answers[i].is_some() {
                continue;
            }
            let answer = solve(&leaves[i])?;
            solved += 1;
            let sure = matches!(answer, LeafAnswer::Solved { odds, .. } if odds == 1.0);
            answers[i] = Some(answer);
            if sure {
                match combine(q, depth, leaves, &answers)? {
                    (Combined::Answer { answer }, stats) => return Ok((answer, stats, solved)),
                    (Combined::Needs { leaves: still }, _) => {
                        needed = vec![false; leaves.len()];
                        for j in still {
                            needed[j as usize] = true;
                        }
                    }
                }
            }
        }
        match combine(q, depth, leaves, &answers)? {
            (Combined::Answer { answer }, stats) => return Ok((answer, stats, solved)),
            (Combined::Needs { leaves: still }, _) => {
                needed = vec![false; leaves.len()];
                for j in still {
                    needed[j as usize] = true;
                }
            }
        }
    }
}

pub(super) fn opened<'a>(q: &Question<'a>, max_positions: u64) -> Result<Opened<'a>, SolveError> {
    let mut opened = open(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        max_positions,
    )?;
    if let Opened::Search(search, _) = &mut opened {
        search.sampling = q.sampling;
    }
    Ok(opened)
}

fn play(s: &mut Session, m: &Move) -> Result<(), SolveError> {
    let done = match m {
        Move::Command { command } => s.submit(command.clone()),
        Move::Choice { picks } => s.answer(picks),
        Move::Chance { outcome } => s.call(outcome.clone()),
    };
    done.map(|_| ()).map_err(|_| SolveError::NotALine)
}

fn key(moves: &[Move]) -> String {
    serde_json::to_string(moves).expect("moves serialize")
}

fn failed(error: &str, too_big: bool) -> SolveError {
    if too_big {
        SolveError::TooBig
    } else {
        SolveError::Leaf(error.to_string())
    }
}

impl Search<'_> {
    /// Searching one move deeper, `m` the move: the walk of a split keeps the moves from the
    /// node down to the subproblems.
    pub(super) fn deeper<T>(&self, m: impl FnOnce() -> Move, f: impl FnOnce() -> T) -> T {
        let tracked = match &*self.frontier.borrow() {
            None => return f(),
            Some(frontier) => self.depth.get() < frontier.depth,
        };
        if tracked {
            self.path.borrow_mut().push(m());
        }
        self.depth.set(self.depth.get() + 1);
        let out = f();
        self.depth.set(self.depth.get() - 1);
        if tracked {
            self.path.borrow_mut().pop();
        }
        out
    }

    /// Whether the walk is planning a split: a subproblem's value is only a stand-in then.
    pub(super) fn planning(&self) -> bool {
        matches!(
            &*self.frontier.borrow(),
            Some(Frontier {
                mode: Mode::Plan(_),
                ..
            })
        )
    }

    /// Whether the walk is splitting or combining: no transposition table then, since a
    /// subproblem's value may be a stand-in, and the plan and the combined walk must reach the
    /// same subproblems.
    pub(super) fn splitting(&self) -> bool {
        self.frontier.borrow().is_some()
    }

    /// At a subproblem of the split: planning, it's noted and counts 0; combining, its odds,
    /// or unknown (NaN) while it has none. `None` anywhere else, or at a position the plan
    /// didn't reach (the search goes on there).
    pub(super) fn leaf_value(&self, s: &Session, asleep: &[Command]) -> Option<Result<Est, SolveError>> {
        if !self.at_leaf(s) {
            return None;
        }
        let mut frontier = self.frontier.borrow_mut();
        match &mut frontier.as_mut()?.mode {
            Mode::Plan(leaves) => {
                // Too many: this split is too deep (`split`), so the walk stops here.
                if leaves.len() >= MOST_LEAVES {
                    return Some(Err(SolveError::TooBig));
                }
                leaves.push(Leaf {
                    moves: self.path.borrow().clone(),
                    asleep: asleep.to_vec(),
                });
                Some(Ok(Est::exact(0.0)))
            }
            Mode::Combine {
                places,
                answers,
                needed,
            } => {
                let i = *places.get(&key(&self.path.borrow()))?;
                Some(match &answers[i] {
                    Some(LeafAnswer::Solved {
                        odds, var, sampled, ..
                    }) => Ok(Est {
                        odds: *odds,
                        var: *var,
                        sampled: *sampled,
                    }),
                    Some(LeafAnswer::Failed { error, too_big }) if needed.is_empty() => {
                        Err(failed(error, *too_big))
                    }
                    Some(LeafAnswer::Failed { .. }) => Ok(Est::exact(f64::NAN)),
                    None => {
                        if !needed.contains(&i) {
                            needed.push(i);
                        }
                        Ok(Est::exact(f64::NAN))
                    }
                })
            }
        }
    }

    /// As `leaf_value`, the subproblem's line tree when combining (a stand-in while it has no
    /// answer: the walk's tree is only kept once every subproblem it reached has one).
    pub(super) fn leaf_line(&self, s: &Session) -> Option<Result<LineStep, SolveError>> {
        if !self.at_leaf(s) {
            return None;
        }
        let mut frontier = self.frontier.borrow_mut();
        match &mut frontier.as_mut()?.mode {
            Mode::Plan(_) => None,
            Mode::Combine {
                places,
                answers,
                needed,
            } => {
                let i = *places.get(&key(&self.path.borrow()))?;
                Some(match &answers[i] {
                    Some(LeafAnswer::Solved { line, .. }) => Ok((**line).clone()),
                    Some(LeafAnswer::Failed { error, too_big }) if needed.is_empty() => {
                        Err(failed(error, *too_big))
                    }
                    Some(LeafAnswer::Failed { .. }) => Ok(LineStep::End { reached: false }),
                    None => {
                        if !needed.contains(&i) {
                            needed.push(i);
                        }
                        Ok(LineStep::End { reached: false })
                    }
                })
            }
        }
    }

    /// Planning, whether a chance step above the subproblems has too many outcomes to walk
    /// (more sets of prints than the most subproblems allowed): then the split is too deep.
    pub(super) fn too_many_to_plan(&self, chance: &Chance) -> bool {
        if !self.planning() {
            return false;
        }
        let count = match chance.kind {
            ChanceKind::Cards { count, .. } | ChanceKind::Prizes { count, .. } => count,
            ChanceKind::CoinFlip => return false,
        };
        // At most this many sets of prints: each print taken 0 to `count` times.
        let sets = chance
            .pool
            .iter()
            .map(|(_, n)| (*n).min(count) as f64 + 1.0)
            .product::<f64>();
        sets > MOST_LEAVES as f64
    }

    /// Whether this position is a subproblem: at the split's depth, where the player commands
    /// or someone chooses or chance calls.
    fn at_leaf(&self, s: &Session) -> bool {
        let at_depth = matches!(&*self.frontier.borrow(), Some(f) if f.depth == self.depth.get());
        at_depth
            && match s.pause() {
                Pause::Commands(player) => *player == self.player,
                Pause::Choice(_) | Pause::Chance(_) => true,
                Pause::Ended | Pause::Stopped(_) => false,
            }
    }
}
