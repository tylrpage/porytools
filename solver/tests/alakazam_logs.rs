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

/// Your hand just after your last mulligan, as prints, sorted.
fn kept_hand(log: &str, name: &str) -> Vec<String> {
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(log, &cards(), &input);
    assert_eq!(r.stop, None);
    let after_mulligan = r
        .record
        .nodes
        .iter()
        .rposition(|n| matches!(n.action.kind, game::ActionKind::Mulligan { player: 0 }))
        .unwrap();
    let s = game::fold(&r.record, Some(after_mulligan)).unwrap();
    assert_eq!(s.players[0].hand.len(), 7);
    let mut hand: Vec<String> = s.players[0]
        .hand
        .iter()
        .map(|&id| s.print_of(id).unwrap_or("?").to_string())
        .collect();
    hand.sort();
    hand
}

/// The hand kept in `alakazam-dragapult`, from the game: Dunsparce and Abra put down at
/// setup; Hilda and Buddy-Buddy Poffin played on turn 1 before any draw named them; Unfair
/// Stamp's list of the 7 cards shuffled away names the last three, with the other four
/// accounted for by named draws (Alakazam, Wondrous Patch, Telepathic, the Battle Cage prize).
const DRAGAPULT_KEPT: [&str; 7] = [
    "ASC-197", // Nighttime Mine
    "JTG-120", // Dunsparce
    "MEG-125", // Rare Candy
    "MEG-125", "MEG-54",  // Abra
    "TEF-144", // Buddy-Buddy Poffin
    "WHT-84",  // Hilda
];

#[test]
fn your_kept_hand_after_a_mulligan_is_filled_in_from_the_game() {
    // Live lists your first hand under the opening-hand line (the same seven as "Cards
    // revealed from Mulligan 1"); the hand you keep is never listed. The record names every
    // card of it that the game shows later.
    let name = "alakazam-dragapult";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    assert_eq!(kept_hand(&log, name), DRAGAPULT_KEPT);
    // Cut before your first turn, only the two Pokémon put down are shown; the rest stay unknown.
    let cut = &log[..log.find("\n\nPlayer's Turn").unwrap()];
    assert_eq!(
        kept_hand(cut, name),
        ["?", "?", "?", "?", "?", "JTG-120", "MEG-54"]
    );
}

#[test]
fn a_kept_hand_the_log_lists_is_read() {
    // Should Live start listing the hand you keep, each plausible way is read. The log is
    // cut before your first turn, so nothing later in the game could fill the hand in instead.
    let name = "alakazam-dragapult";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let log = log[..log.find("\n\nPlayer's Turn").unwrap()].to_string();
    let first = "Dudunsparce, Lillie's Pearl, Dawn, Basic Psychic Energy, Rare Candy, Dawn, Nighttime Mine";
    let kept = "Dunsparce, Abra, Hilda, Buddy-Buddy Poffin, Rare Candy, Rare Candy, Nighttime Mine";
    let mulligan = format!("Player took a mulligan.\n- Cards revealed from Mulligan 1\n   • {first}\n");
    assert_eq!(log.matches(first).count(), 2);
    let variants = [
        // The opening-hand line lists the kept hand.
        log.replacen(first, kept, 1),
        // A drawn list on the mulligan line.
        log.replacen(
            &mulligan,
            &format!("{mulligan}- 7 drawn cards.\n   • {kept}\n"),
            1,
        ),
        // A second opening-hand line.
        log.replacen(
            &mulligan,
            &format!("{mulligan}Player drew 7 cards for the opening hand.\n- 7 drawn cards.\n   • {kept}\n"),
            1,
        ),
    ];
    for (k, v) in variants.iter().enumerate() {
        assert_ne!(v, &log, "variant {k} changed nothing");
        assert_eq!(kept_hand(v, name), DRAGAPULT_KEPT, "variant {k}");
    }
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

#[test]
fn their_mulligan_alakazam_is_one_of_the_four_they_played() {
    // alakazam-mirror: the opponent's mulligan reveals an Alakazam (TWM-82 or MEG-56 by
    // name). Later four of theirs evolve and use Psychic Draw, which only MEG-56 has. A deck
    // holds at most 4 cards of one name, so the revealed one was one of those four: MEG-56,
    // and nothing to ask.
    let name = "alakazam-mirror";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let cards = cards();
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    let line = common::line_of(&log, "Opponent took a mulligan.", 0);
    let asked: Vec<_> = r.questions.iter().filter(|q| q.key.line == line).collect();
    assert!(asked.is_empty(), "{asked:?}");
    assert!(r.prints.iter().all(|p| p.name != "Alakazam"), "{:?}", r.prints);
    let mulligan = r
        .record
        .nodes
        .iter()
        .find(|n| matches!(n.action.kind, game::ActionKind::Mulligan { player: 1 }))
        .unwrap();
    let shown: Vec<&str> = mulligan
        .action
        .changes
        .iter()
        .flat_map(|c| match &c.kind {
            game::ChangeKind::Reveal { cards: shown, .. } => shown.values().map(String::as_str).collect(),
            game::ChangeKind::Draw { cards: drawn, .. } => {
                drawn.iter().filter_map(|c| c.card.as_deref()).collect()
            }
            _ => Vec::new(),
        })
        .filter(|p| cards.of_print(p).is_some_and(|c| c.name == "Alakazam"))
        .collect();
    assert_eq!(shown, ["MEG-56"]);
}
