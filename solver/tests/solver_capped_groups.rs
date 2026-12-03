//! Capped chance groups (ticket M6 23) on a real node: node 26 of the Lucario sample, where
//! Fighting Gong is the player's first look at their deck.

use porytools_solver::engine::{ChanceKind, Command, Pause, Session};
use porytools_solver::game;
use porytools_solver::solver::{Expand, Horizon, Leaf, LeafAnswer, Move, Question, SpeedUps, solve_leaf};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

const GAME: &str = "mlucario-ceruledge";

/// Node 26 as the replay counts them (from 1): your turn 1 going second, before Lillie's
/// Determination, with Fighting Gong in hand.
const BEFORE_LILLIES: usize = 25;

fn choose(n: u32, k: u32) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

#[test]
fn at_node_26_fighting_gongs_prizes_chance_is_two_groups() {
    // Fighting Gong opens with which of the unseen cards are prized: every set of prints is an
    // outcome (117,719). For "Riolu in hand" what matters is whether a Riolu is left in the
    // deck (Fighting Gong takes it) or every Riolu is prized (nothing can get one). The search
    // groups them by Riolu and the outs (25 groups, a few positions each); the line tree
    // still values every outcome (grouped there by ticket 25), so the positions are the small
    // boards' test (`src/solver/tests/capped_groups.rs`) and this one checks the odds.
    let cards = cards();
    let record = import_log(&cards, GAME);
    let node = Some(BEFORE_LILLIES);
    let state = game::fold(&record, node).unwrap();
    let gong = state.players[0]
        .hand
        .iter()
        .copied()
        .find(|&id| {
            state
                .print_of(id)
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == "Fighting Gong")
        })
        .expect("Fighting Gong in hand");
    let command = Command::PlayCard { card: gong };

    // The closed form, from the chance the engine opens with on the record as the player knew
    // it (the Live log knows a prize the player didn't).
    let seen = game::project(&record, 0).unwrap();
    let known = game::as_they_knew_it(&seen, node, 0).unwrap();
    let mut s = Session::at(&cards, known, node, None, 1).unwrap();
    s.submit(command.clone()).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    let ChanceKind::Prizes { count, .. } = chance.kind else {
        panic!("{:?}", chance.kind);
    };
    let riolu = |print: &str| cards.of_print(print).is_some_and(|c| c.name == "Riolu");
    let all: u32 = chance.pool.iter().map(|(_, n)| n).sum();
    let riolus: u32 = chance.pool.iter().filter(|(p, _)| riolu(p)).map(|(_, n)| n).sum();
    assert_eq!(riolus, 3);
    let closed_form = 1.0 - choose(all - riolus, count - riolus) / choose(all, count);

    let goal = in_hand_all(&["Riolu"]);
    let q = Question {
        cards: &cards,
        record: &record,
        node,
        goal: &goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        sampling: None,
    };
    let leaf = Leaf {
        moves: vec![Move::Command { command }],
        asleep: Vec::new(),
    };
    let LeafAnswer::Solved { odds, sampled, .. } = solve_leaf(&q, &leaf, u64::MAX).unwrap() else {
        panic!("not solved");
    };
    assert!(!sampled);
    assert!((odds - closed_form).abs() < 1e-9, "{odds} vs {closed_form}");
}
