//! Helpers for the solver's tests on real records.

use porytools_solver::card_data::Cards;
use porytools_solver::game::Record;
use porytools_solver::import::{self, ImportInput};
use porytools_solver::solver::{CardGroup, Goal, Going, Horizon};

use super::{answer_all, decklist, read};

/// A Live log and its decklist under `tests/fixtures/live/`, imported with every question
/// answered as the record has it.
pub fn import_log(cards: &Cards, name: &str) -> Record {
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

/// Writes a question to `path` as JSON (`record`, `node`, `goal`, `horizon`, `going`), for
/// timing it through the WASM in Node workers.
#[allow(dead_code)]
pub fn write_job(
    path: &str,
    record: &Record,
    node: Option<usize>,
    goal: &Goal,
    horizon: Horizon,
    going: Option<Going>,
) {
    let job = serde_json::json!({
        "record": record.to_json(),
        "node": node,
        "goal": serde_json::to_string(goal).unwrap(),
        "horizon": horizon,
        "going": going,
    });
    std::fs::write(path, job.to_string()).unwrap();
}

/// At least one of each of these names in hand.
pub fn in_hand_all(names: &[&str]) -> Goal {
    Goal::And {
        parts: names
            .iter()
            .map(|name| Goal::InHand {
                cards: CardGroup {
                    names: vec![name.to_string()],
                    prints: Vec::new(),
                },
                at_least: 1,
            })
            .collect(),
    }
}
