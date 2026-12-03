//! The search split across workers (ticket M6 16): the subproblems near the top of the
//! search, each solved on its own, combine into the same odds and the same line tree as one
//! search of the whole. Expected values are the whole search's (checked against brute force
//! and the plain search by the other tests), compared exactly.

use super::*;
use crate::solver::{
    Combined, Expand, GoalAnswer, Going, Leaf, LeafAnswer, Question, Sampling, SolveError, Split, answer,
    combine, solve_in_order, solve_leaf, split,
};

const LILLIES_DETERMINATION: &str = "MEG-119";
const BOSSS_ORDERS: &str = "MEG-114";

fn question<'a>(record: &'a Record, goal: &'a Goal, horizon: Horizon, going: Option<Going>) -> Question<'a> {
    Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon,
        going,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        sampling: None,
    }
}

fn whole(q: &Question) -> GoalAnswer {
    answer(q, u64::MAX).unwrap().0
}

/// A subproblem's answer through JSON, as a worker sends it.
fn solved(q: &Question, leaf: &Leaf) -> Result<LeafAnswer, SolveError> {
    let answer = solve_leaf(q, leaf, u64::MAX)?;
    Ok(serde_json::from_str(&serde_json::to_string(&answer).unwrap()).unwrap())
}

/// Split into at least `target` subproblems where the search has that many, then combined two
/// ways: every subproblem solved (last first, as workers may finish in any order), and only
/// the ones still needed, in order. With how many subproblems there were.
fn split_up(q: &Question, target: usize) -> (GoalAnswer, usize) {
    match split(q, target).unwrap() {
        Split::AlreadyTrue => (GoalAnswer::AlreadyTrue, 0),
        Split::Leaves { depth, leaves } => {
            let mut answers: Vec<Option<LeafAnswer>> = leaves
                .iter()
                .rev()
                .map(|leaf| Some(solved(q, leaf).unwrap()))
                .collect();
            answers.reverse();
            // The combined search takes the workers' answers, not a search of its own.
            let failed = Some(LeafAnswer::Failed {
                error: "stopped".into(),
                too_big: false,
            });
            let stopped = combine(q, depth, &leaves, &vec![failed; leaves.len()]);
            assert_eq!(stopped.err(), Some(SolveError::Leaf("stopped".into())));
            let Combined::Answer { answer: all } = combine(q, depth, &leaves, &answers).unwrap().0 else {
                panic!("every subproblem answered");
            };
            let (in_order, _, _) = solve_in_order(q, depth, &leaves, |leaf| solved(q, leaf)).unwrap();
            assert_eq!(in_order, all);
            (all, leaves.len())
        }
    }
}

/// The same answer, exactly, split into 1, 8, 64 and 1000 subproblems as from one search.
fn same_split_up(q: &Question) -> usize {
    let one = whole(q);
    let mut most = 0;
    for target in [1, 8, 64, 1000] {
        let (many, leaves) = split_up(q, target);
        assert_eq!(many, one, "{:?} split into {leaves}", q.goal);
        most = most.max(leaves);
    }
    most
}

#[test]
fn split_up_the_tiny_decks_goals_have_the_same_odds_and_tree() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    for (goal, _) in tiny_goals() {
        let most = same_split_up(&question(record, &goal, Horizon::ThisTurn, None));
        assert!(most >= 8, "{goal:?}: {most} subproblems at most");
    }
}

#[test]
fn split_up_with_lillies_determination_and_blank_trainers_the_odds_and_tree_are_the_same() {
    let deck: Contents = [
        (RIOLU, 2),
        (MAKUHITA, 2),
        (FIGHTING, 2),
        (LILLIES_DETERMINATION, 2),
        (BLANK_SUPPORTER, 2),
        (BOSSS_ORDERS, 1),
        (BLANK_ITEM, 2),
        (POKE_PAD, 2),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [
        RIOLU,
        LILLIES_DETERMINATION,
        BLANK_SUPPORTER,
        BLANK_ITEM,
        BOSSS_ORDERS,
        FIGHTING,
        MAKUHITA,
    ];
    let prizes = [RIOLU, BLANK_SUPPORTER, BLANK_ITEM, POKE_PAD, MAKUHITA, FIGHTING];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, LILLIES_DETERMINATION);
    let record = s.record();
    let mut most_of_all = 0;
    for goal in [
        in_hand(POKE_PAD, 1),
        in_hand(MAKUHITA, 2),
        Goal::Or {
            parts: vec![in_hand(BLANK_SUPPORTER, 2), in_hand(POKE_PAD, 1)],
        },
    ] {
        let most = same_split_up(&question(record, &goal, Horizon::ThisTurn, None));
        // Thinning before the shuffle leaves fewer first commands for some goals (M6 33).
        assert!(most >= 4, "{goal:?}: {most} subproblems at most");
        most_of_all = most_of_all.max(most);
    }
    assert!(most_of_all >= 8, "{most_of_all} subproblems at most");
}

#[test]
fn split_up_a_setup_goal_from_node_0_has_the_same_odds_and_tree() {
    let deck: Contents = [
        (MAKUHITA, 3),
        (HARIYAMA, 2),
        (LILLIES_DETERMINATION, 1),
        (FIGHTING, 14),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let record = crate::engine::Session::new_game_from_your_view(cards(), deck, 7)
        .record()
        .clone();
    let goal = in_hand(HARIYAMA, 1);
    for going in [Going::First, Going::Second] {
        let most = same_split_up(&question(&record, &goal, Horizon::YourTurn1, Some(going)));
        assert!(most >= 8, "{going:?}: {most} subproblems at most");
    }
}

#[test]
fn a_goal_already_true_splits_into_nothing() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let goal = in_hand(ULTRA_BALL, 1);
    let q = question(s.record(), &goal, Horizon::ThisTurn, None);
    assert_eq!(split(&q, 8).unwrap(), Split::AlreadyTrue);
}

#[test]
fn split_up_an_estimate_is_the_same_estimate_and_tree_as_one_search() {
    let sampling = Some(Sampling {
        above: 3,
        samples: 16,
        seed: 0,
    });
    let deck: Contents = TRAINER_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let s = your_turn_1_going_second(deck, &TRAINER_HAND, 0, &TRAINER_PRIZES, LILLIES_DETERMINATION);
    for goal in trainer_goals() {
        let q = Question {
            sampling,
            ..question(s.record(), &goal, Horizon::ThisTurn, None)
        };
        same_split_up(&q);
        // Riolu and Poké Pad: the ceiling is 0 from the start (M6 31: on with Lillie's
        // Determination in hand too), an exact 0 that never reaches a sampled step.
        let exact_0 = matches!(whole(&q), GoalAnswer::Odds { odds, margin: None, .. } if odds == 0.0);
        let riolu_and_pad = goal
            == Goal::And {
                parts: vec![in_hand(RIOLU, 1), in_hand(POKE_PAD, 1)],
            };
        if riolu_and_pad {
            assert!(exact_0, "{goal:?}");
        } else {
            assert!(
                matches!(whole(&q), GoalAnswer::Odds { margin: Some(_), .. }),
                "{goal:?}"
            );
        }
    }
    let deck: Contents = [
        (MAKUHITA, 3),
        (HARIYAMA, 2),
        (LILLIES_DETERMINATION, 1),
        (FIGHTING, 14),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let record = crate::engine::Session::new_game_from_your_view(cards(), deck, 7)
        .record()
        .clone();
    let goal = in_hand(HARIYAMA, 1);
    for going in [Going::First, Going::Second] {
        let q = Question {
            sampling,
            ..question(&record, &goal, Horizon::YourTurn1, Some(going))
        };
        assert!(same_split_up(&q) > 1);
    }
}
