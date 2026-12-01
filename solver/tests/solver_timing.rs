//! The solver's timing on a real mid-turn node (ticket M6 05): a real decklist and Live log,
//! after the draw, with a search card in hand. No budget yet; the figure goes in the roadmap.
//! Run with `cargo test --release --test solver_timing -- --ignored --nocapture`.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::game::{self, ActionKind, Record};
use porytools_solver::import::{self, ImportInput};
use porytools_solver::solver::{CardGroup, Goal, Horizon, odds_counted};

mod common;
use common::{answer_all, cards, decklist, read};

fn import_log(cards: &Cards, name: &str) -> Record {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let mut input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, cards, &input);
    input.answers = answer_all(&r);
    let r = import::import(&log, cards, &input);
    assert_eq!(r.stop, None);
    r.record
}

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
        eprintln!(
            "node {i}, turn {}: {hand:?}\n  deck: {:?}\n  not seen yet: {:?}",
            state.turn, own.known_in_deck, own.not_seen_yet
        );
    }
    // By default your turn 4 after the draw (Ultra Ball, and Meowth ex to find Lillie's
    // Determination), Solrock and Riolu in hand. NODE and GOAL (names, comma-separated, all
    // of them) pick another; the list above shows each of your turns.
    let node: usize = std::env::var("NODE")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(44);
    let names = std::env::var("GOAL").unwrap_or("Solrock,Riolu".into());
    let goal = Goal::And {
        parts: names.split(',').map(in_hand).collect(),
    };
    let start = Instant::now();
    let result = odds_counted(&cards, &record, Some(node), &goal, Horizon::ThisTurn);
    eprintln!("node {node}, {goal:?}: {result:?} in {:?}", start.elapsed());
}
