//! Setup goals on an import (ticket M6 15): an import's setup nodes take the same setup
//! horizons, with who goes first fixed by the record, even at nodes before the choice.

use porytools_solver::game::{self, ActionKind};
use porytools_solver::solver::{
    CardGroup, Goal, GoalOdds, Going, Horizon, SolveError, SpeedUps, odds_going_with,
};

mod common;
use common::cards;
use common::solver::import_log;

fn in_hand(name: &str) -> Goal {
    Goal::InHand {
        cards: CardGroup {
            names: vec![name.into()],
            prints: Vec::new(),
        },
        at_least: 1,
    }
}

#[test]
fn an_imports_setup_nodes_follow_who_went_first_in_the_record() {
    let cards = cards();
    // You (player 0) called tails, your opponent won and went first.
    let record = import_log(&cards, "mlucario-ceruledge");
    let flip = record
        .nodes
        .iter()
        .position(|n| matches!(n.action.kind, ActionKind::OpeningCoinFlip { .. }))
        .unwrap();
    let hand = record
        .nodes
        .iter()
        .position(|n| n.action.kind == ActionKind::OpeningHand { player: 0 })
        .unwrap();
    assert_eq!(game::fold(&record, Some(hand)).unwrap().first_player, Some(1));
    let goal = in_hand("Gravity Mountain");
    let solve = |node, going| {
        odds_going_with(
            &cards,
            &record,
            Some(node),
            &goal,
            Horizon::YourTurn1,
            going,
            SpeedUps::ALL,
        )
        .map(|(answer, _)| answer)
    };

    // Before the choice, the record still says: going first is refused.
    assert_eq!(solve(flip, Some(Going::First)), Err(SolveError::GoingFixed));
    // Your opening hand has Gravity Mountain, and nothing makes you give it up by your
    // turn 1 (your opponent's turn 1 comes first).
    assert_eq!(solve(hand, None), Ok(GoalOdds::Odds { odds: 1.0 }));
    assert_eq!(solve(hand, Some(Going::Second)), solve(hand, None));
    assert_eq!(solve(hand, Some(Going::First)), Err(SolveError::GoingFixed));
}

#[test]
fn a_turns_horizon_at_a_setup_node_and_a_setup_horizon_in_a_turn_are_refused() {
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    let goal = in_hand("Gravity Mountain");
    let turn = record
        .nodes
        .iter()
        .position(|n| matches!(n.action.kind, ActionKind::StartTurn { player: 0 }))
        .unwrap();
    let setup = |horizon| {
        odds_going_with(&cards, &record, Some(turn), &goal, horizon, None, SpeedUps::ALL)
            .map(|(answer, _)| answer)
    };
    assert_eq!(setup(Horizon::YourTurn2), Err(SolveError::NotSetup));
    let at_setup = odds_going_with(
        &cards,
        &record,
        Some(0),
        &goal,
        Horizon::ThisTurn,
        None,
        SpeedUps::ALL,
    );
    assert_eq!(at_setup.map(|(answer, _)| answer), Err(SolveError::NotATurn));
}
