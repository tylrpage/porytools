//! The solver's timing on a real mid-turn node (tickets M6 05 and 10): a real decklist and
//! Live log, after the draw, with a search card in hand. No budget yet; the figures go in the
//! roadmap. Run with `cargo test --release --test solver_timing -- --ignored --nocapture`.
//! NODE and GOAL (names, comma-separated, all of them) pick the node and goal; PLAIN=1 also
//! runs the plain search (no speed-ups) and checks it gives the same odds; NEXT=1 asks by next
//! turn instead of this turn; NO_CEILING=1 also runs without the ceiling stop (same odds);
//! BUDGET gives up past that many positions (to time a search
//! that doesn't finish).

use std::time::Instant;

use porytools_solver::game::{self, ActionKind};
use porytools_solver::solver::{Horizon, SpeedUps, odds_within};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

#[test]
#[ignore]
fn timing_on_a_real_mid_turn_node() {
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    for (i, node) in record.nodes.iter().enumerate() {
        if !matches!(node.action.kind, ActionKind::StartTurn { player: 0 }) {
            continue;
        }
        let state = game::fold(&record, Some(i)).unwrap();
        let hand: Vec<String> = state.players[0]
            .hand
            .iter()
            .map(|&id| {
                let print = state.print_of(id).unwrap_or("?");
                cards
                    .of_print(print)
                    .map_or(print.to_string(), |c| c.name.clone())
            })
            .collect();
        let known = game::knowledge(&record, Some(i), 0).unwrap();
        let own = known.players[0].own_deck.clone().unwrap();
        let names = |list: &Vec<(String, u32)>| -> Vec<(String, u32)> {
            list.iter()
                .map(|(p, n)| (cards.of_print(p).map_or(p.clone(), |c| c.name.clone()), *n))
                .collect()
        };
        eprintln!(
            "node {i}, turn {}: {hand:?}\n  deck: {:?}",
            state.turn,
            names(&own.known_in_deck)
        );
    }
    // By default your turn 4 after the draw (Ultra Ball, and Meowth ex to find Lillie's
    // Determination), Solrock and Riolu in hand.
    let node: usize = std::env::var("NODE")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(44);
    let names = std::env::var("GOAL").unwrap_or("Solrock,Riolu".into());
    let goal = in_hand_all(&names.split(',').collect::<Vec<_>>());
    let horizon = match std::env::var("NEXT") {
        Ok(_) => Horizon::NextTurn,
        Err(_) => Horizon::ThisTurn,
    };
    if let Ok(path) = std::env::var("JOB") {
        common::solver::write_job(&path, &record, Some(node), &goal, horizon, None);
        return;
    }
    let mut runs = vec![("speed-ups", SpeedUps::ALL)];
    if std::env::var("PLAIN").is_ok() {
        runs.push(("plain", SpeedUps::NONE));
    }
    if std::env::var("NO_CEILING").is_ok() {
        let speed_ups = SpeedUps {
            ceiling: false,
            ..SpeedUps::ALL
        };
        runs.push(("no ceiling stop", speed_ups));
    }
    let budget: u64 = std::env::var("BUDGET")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(u64::MAX);
    let mut answers = Vec::new();
    for (label, speed_ups) in runs {
        let start = Instant::now();
        let result = odds_within(&cards, &record, Some(node), &goal, horizon, speed_ups, budget);
        let took = start.elapsed();
        let per_second = match &result {
            Ok((_, stats)) => stats.positions as f64 / took.as_secs_f64(),
            Err(_) => budget as f64 / took.as_secs_f64(),
        };
        eprintln!(
            "node {node}, {names}, {horizon:?}, {label}: {result:?} in {took:?}, {per_second:.0} positions/s"
        );
        answers.push(result.map(|(odds, _)| odds));
    }
    for other in &answers[1..] {
        assert_eq!(&answers[0], other);
    }
}
