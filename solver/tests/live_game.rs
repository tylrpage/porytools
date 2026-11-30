//! The owner's PTCG Live sample game: `fixtures/ptcgl-game.json` is the importer's result for
//! `fixtures/live/ptcgl-game.txt`, so it can't drift from the importer. Regenerate it with
//! `UPDATE_FIXTURES=1 cargo test --test live_game`.

use porytools_solver::game::{self, ChangeKind, Record};
use porytools_solver::import::{self, ImportInput};
use serde_json::Value;

mod common;
use common::{answer_all, cards, decklist, read};

fn import_game() -> Record {
    import_game_with(&[])
}

fn import_game_with(prizes: &[&str]) -> Record {
    let log = read("tests/fixtures/live/ptcgl-game.txt");
    let cards = cards();
    let mut input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/ptcgl-game.deck.txt")),
        prizes: prizes.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    };
    let r = import::import(&log, &cards, &input);
    // Dunsparce is PRE-79 (the pick the importer offers first).
    input.answers = answer_all(&r);
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    r.record
}

const PATH: &str = "tests/fixtures/ptcgl-game.json";

#[test]
fn the_sample_record_is_what_the_importer_makes_of_its_log() {
    let json =
        serde_json::to_string_pretty(&serde_json::from_str::<Value>(&import_game().to_json()).unwrap())
            .unwrap()
            + "\n";
    if std::env::var("UPDATE_FIXTURES").is_ok() {
        std::fs::write(format!("{}/{PATH}", env!("CARGO_MANIFEST_DIR")), &json).unwrap();
    }
    let old: Value = serde_json::from_str(&read(PATH)).unwrap();
    let new: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(old, new, "run with UPDATE_FIXTURES=1 to regenerate");
}

#[test]
fn your_first_deck_search_turns_your_prizes_face_up() {
    // The log's first Poké Pad ("Player drew Applin") is your first deck search, node 10.
    // The log never shows your prizes, so the sample record holds none by print: fill in
    // six cards the log never shows (Seaking, Shaymin, Rabsca, Psyduck, Kieran, Secret Box).
    let record = import_game_with(&["PRE-21", "DRI-10", "TEF-24", "ASC-39", "PRE-113", "TWM-163"]);
    let search = record
        .nodes
        .iter()
        .position(|n| {
            n.action
                .changes
                .iter()
                .any(|c| matches!(c.kind, ChangeKind::LookAtDeck { player: 0, .. }))
        })
        .expect("a deck search");
    assert_eq!(search, 10);
    for node in 0..search {
        let k = game::knowledge(&record, Some(node), 0).unwrap();
        assert!(
            k.players[0].prizes.iter().all(|c| c.card.is_none()),
            "node {node}"
        );
    }
    for node in search..record.nodes.len() {
        let k = game::knowledge(&record, Some(node), 0).unwrap();
        assert!(
            k.players[0].prizes.iter().all(|c| c.card.is_some()),
            "node {node} {:?}",
            k.players[0].prizes
        );
    }
}
