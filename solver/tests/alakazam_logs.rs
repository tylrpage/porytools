//! A friend's Alakazam games on PTCG Live (2026-11-11 to 11-14), each imported end to end
//! with the list played: 4 Telepathic + 2 Basic Psychic Energy, or from 11/14 on 3 + 3.
//! Every open question is answered with the record's current pick.

use porytools_solver::game::{self, action::EndReason};
use porytools_solver::import::{self, ImportInput, PlayedPrints};

mod common;
use common::{answer_all, cards, decklist, read};

/// The fixture, who won (0 = You), and how.
const GAMES: &[(&str, u8, EndReason)] = &[
    ("alakazam-mrayquaza", 0, EndReason::Prizes),
    ("alakazam-mkangaskhan", 0, EndReason::Prizes),
    ("alakazam-mgolisopod", 1, EndReason::Concede),
    ("alakazam-mlucario", 1, EndReason::Prizes),
    ("alakazam-dragapult", 0, EndReason::Prizes),
    ("alakazam-mabomasnow", 0, EndReason::Concede),
    ("alakazam-ragingbolt", 1, EndReason::Prizes),
    ("alakazam-ogerpon-meganium", 1, EndReason::Prizes),
    ("alakazam-mlucario-2", 1, EndReason::Prizes),
    ("alakazam-mirror", 0, EndReason::Concede),
    ("alakazam-talonflame", 1, EndReason::Prizes),
    ("alakazam-ogerpon-venusaur", 0, EndReason::Concede),
    ("alakazam-mrayquaza-2", 0, EndReason::Concede),
    ("alakazam-igglybuff", 1, EndReason::Prizes),
    ("alakazam-gengar", 1, EndReason::Concede),
    ("alakazam-hydrapple", 1, EndReason::Prizes),
    ("alakazam-mrayquaza-3", 1, EndReason::Concede),
    ("alakazam-dragapult-2", 1, EndReason::Concede),
];

#[test]
fn every_game_imports() {
    let cards = cards();
    for &(name, winner, reason) in GAMES {
        let log = read(&format!("tests/fixtures/live/{name}.txt"));
        let mut input = ImportInput {
            decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
            ..Default::default()
        };
        let first = import::import(&log, &cards, &input);
        assert_eq!(first.stop, None, "{name}");
        // The opponent's prints: every option, so the per-copy questions stay.
        input.played = first
            .prints
            .iter()
            .map(|p| PlayedPrints {
                name: p.name.clone(),
                prints: p.options.clone(),
            })
            .collect();
        let r = import::import(&log, &cards, &input);
        input.answers = answer_all(&r);
        let done = import::import(&log, &cards, &input);
        assert_eq!(done.stop, None, "{name}");
        assert!(done.questions.is_empty(), "{name}: {:?}", done.questions);
        assert!(
            game::check(&done.record).is_empty(),
            "{name}: {:?}",
            game::check(&done.record)
        );
        let end = game::fold(&done.record, done.record.main_line_end()).unwrap();
        let result = end.result.unwrap_or_else(|| panic!("{name}: the game ended"));
        assert_eq!((result.winner, result.reason), (Some(winner), reason), "{name}");
    }
}

#[test]
fn your_kept_hand_after_a_mulligan_is_unknown() {
    // Live lists your first hand under the opening-hand line (the same seven as "Cards
    // revealed from Mulligan 1"); the hand you keep is never listed. In this game it held
    // the Flutter Mane you started with.
    let name = "alakazam-ragingbolt";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, &cards(), &input);
    assert_eq!(r.stop, None);
    let after_mulligan = r
        .record
        .nodes
        .iter()
        .position(|n| matches!(n.action.kind, game::ActionKind::Mulligan { player: 0 }))
        .unwrap();
    let s = game::fold(&r.record, Some(after_mulligan)).unwrap();
    assert_eq!(s.players[0].hand.len(), 7);
    assert!(s.players[0].hand.iter().all(|&id| s.print_of(id).is_none()));
}

#[test]
fn two_mulligans_on_one_line() {
    // "Player took 2 mulligans." with both hands revealed under it.
    let name = "alakazam-mkangaskhan";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, &cards(), &input);
    assert_eq!(r.stop, None);
    let mulligans = r
        .record
        .nodes
        .iter()
        .filter(|n| matches!(n.action.kind, game::ActionKind::Mulligan { player: 0 }))
        .count();
    assert_eq!(mulligans, 2);
}
