//! The solver (`docs/solver.md`): how often the turn player reaches a goal from a node of a
//! record, playing the best line. Expectimax over the engine's full legal commands, from the
//! record projected to the turn player's view: at each of their decisions the best option, at
//! each chance step the average over its outcomes (a draw as one outcome per set of prints).
//! Exact, not sampled.
//!
//! So far: In hand goals by the end of this turn (M6 05).

use std::cell::Cell;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::Cards;
use crate::engine::{Command, EngineError, Pause, Pick, Session};
use crate::game::state::Phase;
use crate::game::{self, Player, Print, Record, RecordError, State, Viewer};

#[cfg(test)]
mod tests;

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
    And {
        parts: Vec<Goal>,
    },
    Or {
        parts: Vec<Goal>,
    },
}

/// When the goal must hold by.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Horizon {
    /// The end of the turn the node is in.
    ThisTurn,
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
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::Record(e) => write!(f, "{e}"),
            SolveError::NotATurn => write!(f, "the node isn't in a player's turn"),
            SolveError::NotYourTurn => write!(f, "the node is in the other player's turn"),
            SolveError::OpponentsChoice => write!(f, "the opponent has a choice during the turn"),
            SolveError::Engine(e) => write!(f, "the engine stopped: {e:?}"),
        }
    }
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
    odds_counted(cards, record, node, goal, horizon).map(|(answer, _)| answer)
}

/// As `odds`, with how many positions the search visited (for timings).
pub fn odds_counted(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
) -> Result<(GoalOdds, u64), SolveError> {
    let Horizon::ThisTurn = horizon;
    let seed = seed(record, node, goal);
    let open = |record: Record| Session::at(cards, record, node, None, seed).map_err(SolveError::Record);
    let s = open(record.clone())?;
    if let Pause::Stopped(e) = s.pause() {
        return Err(SolveError::Engine(e.clone()));
    }
    let state = s.state();
    let player = match state.turn_player() {
        Some(player) if state.phase == Phase::Play => player,
        _ => return Err(SolveError::NotATurn),
    };
    let s = match record.viewpoint {
        Viewer::Player(viewer) if viewer == player => s,
        Viewer::Player(_) => return Err(SolveError::NotYourTurn),
        Viewer::All => open(game::project(record, player).map_err(SolveError::Record)?)?,
    };
    let search = Search {
        cards,
        goal,
        player,
        turn: s.state().turn,
        positions: Cell::new(0),
    };
    if search.holds(s.state()) {
        return Ok((GoalOdds::AlreadyTrue, 0));
    }
    let odds = search.value(&s)?;
    Ok((GoalOdds::Odds { odds }, search.positions.get()))
}

struct Search<'a> {
    cards: &'a Cards,
    goal: &'a Goal,
    player: Player,
    turn: u32,
    positions: Cell<u64>,
}

impl Search<'_> {
    fn holds(&self, state: &State) -> bool {
        self.holds_part(self.goal, state)
    }

    fn holds_part(&self, goal: &Goal, state: &State) -> bool {
        match goal {
            Goal::InHand { cards, at_least } => {
                let hand = &state.players[self.player as usize].hand;
                let n = hand.iter().filter(|&&id| self.in_group(cards, state, id)).count();
                n as u32 >= *at_least
            }
            Goal::And { parts } => parts.iter().all(|g| self.holds_part(g, state)),
            Goal::Or { parts } => parts.iter().any(|g| self.holds_part(g, state)),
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
        if self.holds(s.state()) { 1.0 } else { 0.0 }
    }

    /// The odds from this point of the turn, playing the best line.
    fn value(&self, s: &Session) -> Result<f64, SolveError> {
        self.positions.set(self.positions.get() + 1);
        if s.state().turn != self.turn {
            // The turn ended on the way (an effect that ends it).
            return Ok(self.checked(s));
        }
        match s.pause() {
            Pause::Commands(player) if *player == self.player => {
                // Attacking or ending the turn is where the goal is checked.
                let mut best = self.checked(s);
                for (command, verdict) in s.legal_commands() {
                    if best == 1.0 {
                        break;
                    }
                    if verdict.is_err() || matches!(command, Command::EndTurn | Command::Attack { .. }) {
                        continue;
                    }
                    let mut next = s.clone();
                    next.submit(command).expect("a legal command runs");
                    best = best.max(self.value(&next)?);
                }
                Ok(best)
            }
            Pause::Commands(_) | Pause::Ended => Ok(self.checked(s)),
            Pause::Choice(choice) if choice.player == self.player => {
                let mut best: f64 = 0.0;
                for picks in pick_sets(&choice.options, choice.min, choice.max) {
                    if best == 1.0 {
                        break;
                    }
                    let mut next = s.clone();
                    next.answer(&picks).expect("an allowed answer");
                    best = best.max(self.value(&next)?);
                }
                Ok(best)
            }
            Pause::Choice(_) => Err(SolveError::OpponentsChoice),
            Pause::Chance(chance) => {
                let mut sum = 0.0;
                for (outcome, p) in chance.outcomes() {
                    let mut next = s.clone();
                    next.call(outcome).expect("a possible outcome");
                    sum += p * self.value(&next)?;
                }
                Ok(sum)
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
        }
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
