//! The line tree (ticket M6 08): every path is a line that can be written as a branch of the
//! record, each chance step's outcomes sum to 1 with the step's odds their weighted average,
//! and each decision's option is the best of the legal ones by the plain search
//! (`SpeedUps::NONE`).

use super::*;
use crate::engine::{ChanceKind, Command, Pause, Session};
use crate::game::{self, State};
use crate::solver::{
    ChanceStep, Expand, GoalAnswer, LineStep, LineTree, Move, Opened, Search, line_tree_from, line_tree_with,
    open, pick_sets,
};

const EPS: f64 = 1e-9;

/// Whether an In hand goal (and/or of In hand parts) holds in a state: counted here from the
/// hand's cards by name.
fn in_hand_holds(goal: &Goal, state: &State) -> bool {
    match goal {
        Goal::InHand {
            cards: group,
            at_least,
        } => {
            let n = state.players[0]
                .hand
                .iter()
                .filter(|&&id| {
                    let print = state.print_of(id).unwrap();
                    group.names.contains(&cards().of_print(print).unwrap().name)
                        || group.prints.iter().any(|p| p == print)
                })
                .count();
            n as u32 >= *at_least
        }
        Goal::And { parts } => parts.iter().all(|g| in_hand_holds(g, state)),
        Goal::Or { parts } => parts.iter().any(|g| in_hand_holds(g, state)),
        other => panic!("not an In hand goal: {other:?}"),
    }
}

fn tree_of(record: &Record, goal: &Goal, speed_ups: SpeedUps, expand: Expand) -> LineTree {
    let node = record.main_line_end();
    let (answer, _) =
        line_tree_with(cards(), record, node, goal, Horizon::ThisTurn, speed_ups, expand).unwrap();
    match answer {
        GoalAnswer::Odds { tree, .. } => *tree,
        GoalAnswer::AlreadyTrue => panic!("already true"),
    }
}

/// Walks a tree alongside a session playing its moves, checking each step against the plain
/// search. Returns the lines it found ended (reached or not).
struct Walk<'a> {
    goal: &'a Goal,
    plain: Search<'a>,
    base: usize,
    lines: usize,
}

impl Walk<'_> {
    fn plain_value(&self, s: &Session) -> f64 {
        self.plain.value(s, &[]).unwrap()
    }

    fn step(&mut self, step: &LineStep, s: &Session, chances: usize) {
        let written = s.record().nodes.len();
        let nodes_after = |next: &Session| serde_json::to_string(&next.record().nodes[written..]).unwrap();
        let json = |nodes: &[crate::game::record::Node]| serde_json::to_string(nodes).unwrap();
        match step {
            LineStep::Command {
                odds,
                command,
                nodes,
                next,
            } => {
                assert_eq!(s.pause(), &Pause::Commands(0));
                // The best of checking the goal now and every legal command, by the plain
                // search.
                let mut best = self.plain.checked(s);
                let mut mine = None;
                for (c, verdict) in s.legal_commands() {
                    if verdict.is_err() || matches!(c, Command::Attack { .. } | Command::EndTurn) {
                        continue;
                    }
                    let mut after = s.clone();
                    after.submit(c.clone()).unwrap();
                    let v = self.plain_value(&after);
                    best = best.max(v);
                    if c == *command {
                        mine = Some((v, after));
                    }
                }
                let (v, after) = mine.expect("the tree's command is legal");
                assert!(
                    (v - odds).abs() < EPS,
                    "{command:?}: {v} by the plain search vs {odds}"
                );
                assert!(
                    (best - odds).abs() < EPS,
                    "{command:?}: {odds}, but the best is {best}"
                );
                assert_eq!(json(nodes), nodes_after(&after));
                self.step(next, &after, chances);
            }
            LineStep::Choice {
                odds,
                picks,
                nodes,
                next,
            } => {
                let Pause::Choice(choice) = s.pause() else {
                    panic!("no choice here");
                };
                let mut best: f64 = 0.0;
                for answer in pick_sets(&choice.options, choice.min, choice.max) {
                    let mut after = s.clone();
                    after.answer(&answer).unwrap();
                    best = best.max(self.plain_value(&after));
                }
                let mut after = s.clone();
                after.answer(picks).expect("the tree's answer is allowed");
                let v = self.plain_value(&after);
                assert!(
                    (v - odds).abs() < EPS,
                    "{picks:?}: {v} by the plain search vs {odds}"
                );
                assert!(
                    (best - odds).abs() < EPS,
                    "{picks:?}: {odds}, but the best is {best}"
                );
                assert_eq!(json(nodes), nodes_after(&after));
                self.step(next, &after, chances);
            }
            LineStep::Chance {
                odds,
                kind,
                outcomes,
                no_way,
                ..
            } => {
                let Pause::Chance(chance) = s.pause() else {
                    panic!("no chance here");
                };
                let what = match chance.kind {
                    ChanceKind::Cards { .. } => ChanceStep::Draw,
                    ChanceKind::Prizes { .. } => ChanceStep::Prizes,
                    ChanceKind::CoinFlip => ChanceStep::CoinFlip,
                    ChanceKind::TakePrizes { .. } => unreachable!("the solver takes prizes unseen"),
                };
                assert_eq!(*kind, what);
                let rest = no_way.iter();
                let total: f64 = outcomes.iter().map(|o| o.chance).sum::<f64>()
                    + rest.clone().map(|o| o.chance).sum::<f64>();
                assert!((total - 1.0).abs() < EPS, "the chances sum to {total}");
                let weighted: f64 = outcomes.iter().map(|o| o.chance * o.odds).sum::<f64>()
                    + rest.map(|o| o.chance * o.odds).sum::<f64>();
                assert!((weighted - odds).abs() < EPS, "{weighted} weighted vs {odds}");
                assert!(no_way.is_none_or(|o| o.odds == 0.0));
                for pair in outcomes.windows(2) {
                    assert!(pair[0].chance >= pair[1].chance, "likeliest first");
                }
                for branch in outcomes {
                    assert!(branch.odds > 0.0);
                    let mut after = s.clone();
                    after.call(branch.outcome.clone()).expect("a possible outcome");
                    let v = self.plain_value(&after);
                    assert!(
                        (v - branch.odds).abs() < EPS,
                        "{:?}: {v} vs {}",
                        branch.outcome,
                        branch.odds
                    );
                    assert_eq!(json(&branch.nodes), nodes_after(&after));
                    let next = branch.next.as_ref().expect("every outcome expanded");
                    self.step(next, &after, chances + 1);
                }
            }
            LineStep::Options { .. } => panic!("the reference search offers no options"),
            LineStep::End { reached } => {
                self.lines += 1;
                // The line, written as a branch of the record, passes check, and its chance
                // steps are called.
                let line = s.record();
                assert_eq!(game::check(line), Vec::new());
                let called = line.nodes[self.base..].iter().filter(|n| n.called).count();
                assert!(
                    called >= chances.min(1),
                    "{called} called nodes after {chances} chance steps"
                );
                let state = game::fold(line, line.main_line_end()).unwrap();
                assert_eq!(
                    *reached,
                    in_hand_holds(self.goal, &state),
                    "the goal's check at the line's end"
                );
            }
        }
    }
}

fn check_tree(record: &Record, goal: &Goal, speed_ups: SpeedUps) -> usize {
    let tree = tree_of(record, goal, speed_ups, Expand::ALL);
    let node = record.main_line_end();
    let Opened::Search(plain, s) = open(
        cards(),
        record,
        node,
        goal,
        Horizon::ThisTurn,
        None,
        SpeedUps::NONE,
        u64::MAX,
    )
    .unwrap() else {
        panic!("already true");
    };
    assert_eq!(
        &tree.record,
        s.record(),
        "the tree's record is the record as the player knew it"
    );
    let root_plain = plain.value(&s, &[]).unwrap();
    assert!((tree.root.odds() - root_plain).abs() < EPS);
    let mut walk = Walk {
        goal,
        plain,
        base: s.record().nodes.len(),
        lines: 0,
    };
    walk.step(&tree.root, &s, 0);
    walk.lines
}

#[test]
fn every_line_of_the_tree_is_a_branch_that_passes_check_with_the_best_command_at_each_decision() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    let mut lines = 0;
    for (i, (goal, _)) in tiny_goals().into_iter().enumerate() {
        lines += check_tree(record, &goal, SpeedUps::ALL);
        // The tree of the plain search too, on one goal (it's slow).
        if i == 0 {
            lines += check_tree(record, &goal, SpeedUps::NONE);
        }
    }
    assert!(lines > 10, "{lines} lines");
}

#[test]
fn with_supporters_and_blank_trainers_the_tree_is_still_the_best_and_its_lines_pass_check() {
    let deck: Contents = TRAINER_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let s = your_turn_1_going_second(deck, &TRAINER_HAND, 0, &TRAINER_PRIZES, LILLIES_DETERMINATION);
    let record = s.record();
    for goal in trainer_goals() {
        check_tree(record, &goal, SpeedUps::ALL);
    }
}

#[test]
fn a_chance_step_lists_every_outcome_and_its_top_outcomes_lines() {
    let deck: Contents = TRAINER_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let s = your_turn_1_going_second(deck, &TRAINER_HAND, 0, &TRAINER_PRIZES, LILLIES_DETERMINATION);
    let record = s.record();
    let expand = Expand { lines: 1 };
    let (mut chances, mut expanded) = (0, 0);
    for goal in trainer_goals() {
        let tree = tree_of(record, &goal, SpeedUps::ALL, expand);
        let full = tree_of(record, &goal, SpeedUps::ALL, Expand::ALL);
        assert!((tree.root.odds() - full.root.odds()).abs() < EPS);
        let mut moves = Vec::new();
        let mut step = &tree.root;
        loop {
            match step {
                LineStep::Command { command, next, .. } => {
                    moves.push(Move::Command {
                        command: command.clone(),
                    });
                    step = next;
                }
                LineStep::Choice { picks, next, .. } => {
                    moves.push(Move::Choice { picks: picks.clone() });
                    step = next;
                }
                LineStep::Chance { outcomes, no_way, .. } => {
                    chances += 1;
                    assert!(outcomes[0].next.is_some());
                    assert!(outcomes.iter().skip(1).all(|o| o.next.is_none()));
                    // Nothing summed but the outcomes with no way.
                    let total =
                        outcomes.iter().map(|o| o.chance).sum::<f64>() + no_way.map_or(0.0, |o| o.chance);
                    assert!((total - 1.0).abs() < EPS, "{total}");
                    if outcomes.len() >= 2 {
                        // The listed outcome without its line expands on its own, to its odds.
                        let mut to = moves.clone();
                        to.push(Move::Chance {
                            outcome: outcomes[1].outcome.clone(),
                        });
                        let node = record.main_line_end();
                        let line = line_tree_from(
                            cards(),
                            record,
                            node,
                            &goal,
                            Horizon::ThisTurn,
                            None,
                            &to,
                            Expand::ALL,
                        )
                        .unwrap();
                        assert!((line.odds() - outcomes[1].odds).abs() < EPS);
                        expanded += 1;
                    }
                    moves.push(Move::Chance {
                        outcome: outcomes[0].outcome.clone(),
                    });
                    step = outcomes[0].next.as_ref().unwrap();
                }
                LineStep::Options { .. } => panic!("the reference search offers no options"),
                LineStep::End { .. } => break,
            }
        }
    }
    assert!(
        chances >= 1 && expanded >= 1,
        "{chances} chance steps, {expanded} expanded"
    );
}
