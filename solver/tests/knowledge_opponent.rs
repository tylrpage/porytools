//! Replay knowledge, the opponent's deck list (`docs/replay-viewer.md`, "Knowledge"):
//! In their deck or hand, and Seen this game, on real Live imports and a hand-written
//! all-seeing record.

use std::collections::BTreeMap;

use porytools_solver::card_data::Cards;
use porytools_solver::game::knowledge::{OpponentDeck, opponent_deck};
use porytools_solver::game::{self, ActionKind, ChangeKind, Record, Zone};
use porytools_solver::import::{self, ImportInput};
use serde_json::{Value, json};

mod common;
use common::{answer_all, cards, decklist, read};

/// A Live log imported with its decklist, every question answered with the record's pick.
fn import_log(name: &str) -> Record {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let cards = cards();
    let mut input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, &cards, &input);
    input.answers = answer_all(&r);
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None, "{name}");
    r.record
}

/// The name of a card instance, from the state after `node` or at the end.
fn name_of(record: &Record, cards: &Cards, node: usize, id: u32) -> Option<String> {
    let after = game::fold(record, Some(node)).unwrap();
    let end = game::fold(record, record.main_line_end()).unwrap();
    let print = after.print_of(id).or(end.print_of(id))?.to_string();
    Some(cards.of_print(&print)?.name.clone())
}

/// The nodes where `player` played a card of this name from their hand (an Item,
/// Supporter, Stadium or Tool, or a Basic to the Bench), in order.
fn played(record: &Record, cards: &Cards, player: u8, name: &str) -> Vec<usize> {
    (0..record.nodes.len())
        .filter(|&i| match record.nodes[i].action.kind {
            ActionKind::PlayCard { player: p, card } | ActionKind::PlayBasic { player: p, card } => {
                p == player && name_of(record, cards, i, card).as_deref() == Some(name)
            }
            _ => false,
        })
        .collect()
}

/// The nodes where a card of this name came from `player`'s deck into their hand by name.
fn searched(record: &Record, cards: &Cards, player: u8, name: &str) -> Vec<usize> {
    (0..record.nodes.len())
        .filter(|&i| {
            record.nodes[i].action.changes.iter().any(|c| match &c.kind {
                ChangeKind::FromDeck {
                    player: p,
                    cards: found,
                    to,
                    ..
                } => {
                    *p == player
                        && to.zone == Zone::Hand
                        && found.iter().any(|f| {
                            f.card
                                .as_deref()
                                .and_then(|p| cards.of_print(p))
                                .is_some_and(|c| c.name == name)
                        })
                }
                _ => false,
            })
        })
        .collect()
}

/// The first node of `player`'s mulligan.
fn mulligan(record: &Record, player: u8) -> usize {
    record
        .nodes
        .iter()
        .position(|n| matches!(n.action.kind, ActionKind::Mulligan { player: p } if p == player))
        .expect("a mulligan")
}

/// The opponent's two groups by card name: (In their deck or hand, Seen this game).
type Groups = (BTreeMap<String, u32>, BTreeMap<String, u32>);

/// The opponent's deck list as `viewer` knew it at `node`.
fn deck_at(record: &Record, node: Option<usize>, viewer: u8) -> OpponentDeck {
    opponent_deck(record, node, viewer).unwrap()
}

fn their_deck(deck: &OpponentDeck, cards: &Cards) -> Groups {
    let by_name = |contents: &Vec<(String, u32)>| {
        let mut out = BTreeMap::new();
        for (print, n) in contents {
            *out.entry(cards.of_print(print).unwrap().name.clone())
                .or_default() += n;
        }
        out
    };
    (by_name(&deck.in_deck_or_hand), by_name(&deck.seen_this_game))
}

fn counts(list: &[(&str, u32)]) -> BTreeMap<String, u32> {
    list.iter().map(|&(n, c)| (n.to_string(), c)).collect()
}

#[test]
fn their_mulligan_hand_goes_into_their_deck_known() {
    // flead-nszoro: "Cards revealed from Mulligan 1: Lillie's Determination, Buddy-Buddy
    // Poffin ×3, Basic Darkness Energy, Cyrano, Poké Pad", shuffled back. The three Poffins
    // were seen together: Seen this game counts 3.
    let record = import_log("flead-nszoro");
    let cards = cards();
    let node = mulligan(&record, 1);
    let k = deck_at(&record, Some(node), 0);
    let seven = counts(&[
        ("Lillie's Determination", 1),
        ("Buddy-Buddy Poffin", 3),
        ("Basic Darkness Energy", 1),
        ("Cyrano", 1),
        ("Poké Pad", 1),
    ]);
    assert_eq!(their_deck(&k, &cards), (seven.clone(), seven));
    // Before it, nothing is known.
    let k = deck_at(&record, Some(node - 1), 0);
    assert_eq!(their_deck(&k, &cards), Default::default());
}

#[test]
fn a_card_they_searched_into_their_hand_is_known_until_played() {
    // flead-nszoro, the opponent's turn 1: Lillie's Determination (one of the mulligan's
    // seven, now played), then Poké Pad finds N's Zorua, played to the Bench.
    let record = import_log("flead-nszoro");
    let cards = cards();
    let lillie = played(&record, &cards, 1, "Lillie's Determination")[0];
    let k = deck_at(&record, Some(lillie), 0);
    let (in_deck, seen) = their_deck(&k, &cards);
    assert_eq!(in_deck.get("Lillie's Determination"), None);
    assert_eq!(seen["Lillie's Determination"], 1);

    let pad = searched(&record, &cards, 1, "N's Zorua")[0];
    let k = deck_at(&record, Some(pad), 0);
    let (in_deck, _) = their_deck(&k, &cards);
    assert_eq!(in_deck.get("N's Zorua"), Some(&1));
    assert_eq!(in_deck.get("Poké Pad"), None, "played");
    // The face-up card in their hand strip.
    let s = game::fold(&record, Some(pad)).unwrap();
    assert!(s.players[1].hand.iter().any(|&id| {
        s.print_of(id)
            .and_then(|p| cards.of_print(p))
            .is_some_and(|c| c.name == "N's Zorua")
    }));

    let zorua = played(&record, &cards, 1, "N's Zorua")[0];
    let k = deck_at(&record, Some(zorua), 0);
    let (in_deck, seen) = their_deck(&k, &cards);
    assert_eq!(in_deck.get("N's Zorua"), None);
    assert_eq!(seen["N's Zorua"], 1);
}

#[test]
fn their_hand_shuffled_into_their_deck_stays_known_through_their_draws() {
    // alakazam-gengar: Tatsugiri's Attract Customers finds Xerosic's Machinations; next turn
    // their Lillie's Determination shuffles their hand (with it) into their deck. Draws
    // don't clear it; they play it three turns later. The one copy, seen twice, counts 1.
    let record = import_log("alakazam-gengar");
    let cards = cards();
    let found = searched(&record, &cards, 1, "Xerosic's Machinations")[0];
    let lillie = *played(&record, &cards, 1, "Lillie's Determination")
        .iter()
        .find(|&&n| n > found)
        .unwrap();
    let xerosic = played(&record, &cards, 1, "Xerosic's Machinations")[0];
    assert!(found < lillie && lillie < xerosic);
    for node in found..xerosic {
        let k = deck_at(&record, Some(node), 0);
        let (in_deck, seen) = their_deck(&k, &cards);
        assert_eq!(in_deck.get("Xerosic's Machinations"), Some(&1), "node {node}");
        assert_eq!(seen["Xerosic's Machinations"], 1, "node {node}");
    }
    for node in xerosic..record.nodes.len() {
        let k = deck_at(&record, Some(node), 0);
        let (in_deck, seen) = their_deck(&k, &cards);
        assert_eq!(in_deck.get("Xerosic's Machinations"), None, "node {node}");
        assert_eq!(seen["Xerosic's Machinations"], 1, "node {node}");
    }
}

#[test]
fn their_hand_put_on_the_bottom_stays_known_on_the_bottom() {
    // alakazam-mlucario-2: Meowth ex's Last-Ditch Catch finds Boss's Orders; your Special
    // Red Card puts their hand (with it) on the bottom of their deck, where it's a known
    // bottom card (issue #45). They play a Boss's Orders before any shuffle: another copy, as
    // the known one is still under their pool.
    let record = import_log("alakazam-mlucario-2");
    let cards = cards();
    let found = searched(&record, &cards, 1, "Boss's Orders")[0];
    let boss = played(&record, &cards, 1, "Boss's Orders")[0];
    let red_card = played(&record, &cards, 0, "Special Red Card")
        .into_iter()
        .find(|&n| n > found)
        .unwrap();
    assert!(red_card < boss);
    let mut on_bottom = 0;
    for node in found..boss {
        let k = deck_at(&record, Some(node), 0);
        let (in_deck, _) = their_deck(&k, &cards);
        let state = game::fold(&record, Some(node)).unwrap();
        let bottom = state.players[1]
            .deck
            .bottom
            .iter()
            .filter(|&&id| {
                state
                    .print_of(id)
                    .is_some_and(|p| cards.of_print(p).unwrap().name == "Boss's Orders")
            })
            .count();
        on_bottom += usize::from(bottom == 1);
        let known = in_deck.get("Boss's Orders").copied().unwrap_or(0) as usize + bottom;
        assert_eq!(known, 1, "node {node}");
    }
    assert!(on_bottom > 0, "a known bottom card after Special Red Card");
    let k = deck_at(&record, Some(boss), 0);
    let (in_deck, seen) = their_deck(&k, &cards);
    assert_eq!(in_deck.get("Boss's Orders"), None);
    assert_eq!(seen["Boss's Orders"], 2);
}

#[test]
fn their_prizes_stay_face_down() {
    let record = import_log("alakazam-gengar");
    for node in 0..record.nodes.len() {
        let k = game::knowledge(&record, Some(node), 0).unwrap();
        assert!(
            k.players[1].prizes.iter().all(|c| c.card.is_none()),
            "node {node}"
        );
    }
}

// --- An all-seeing record: Iono ---

/// Both players set 1 prize, then the given actions. Each deck: 6 PRE-9 and 4 MEE-1.
fn all_seeing(more: Value) -> Record {
    all_seeing_with(json!([["PRE-9", 6], ["MEE-1", 4]]), more)
}

/// The same with each deck holding `contents` (PRE-9 among them, for the prizes).
fn all_seeing_with(contents: Value, more: Value) -> Record {
    let mut nodes = vec![
        json!({ "type": "chooseFirst", "player": 0, "first": 0, "changes": [] }),
        json!({ "type": "setPrizes", "player": 0, "changes": [{ "type": "fromDeck", "player": 0,
            "cards": [{ "id": 1, "card": "PRE-9" }], "to": { "zone": "prizes" } }] }),
        json!({ "type": "setPrizes", "player": 1, "changes": [{ "type": "fromDeck", "player": 1,
            "cards": [{ "id": 101, "card": "PRE-9" }], "to": { "zone": "prizes" } }] }),
    ];
    nodes.extend(more.as_array().unwrap().iter().cloned());
    let record = json!({
        "format": "porytools-game", "version": 1, "viewpoint": "all", "source": "handwritten",
        "players": [{}, {}],
        "start": { "players": [
            { "deck": { "count": 10, "contents": contents.clone() } },
            { "deck": { "count": 10, "contents": contents } }
        ] },
        "nodes": nodes.into_iter().map(|a| json!({ "action": a })).collect::<Vec<_>>(),
    });
    let record = Record::from_json(&record.to_string()).unwrap();
    assert!(game::check(&record).is_empty(), "{:?}", game::check(&record));
    record
}

fn prints(contents: &[(String, u32)]) -> Vec<(&str, u32)> {
    contents.iter().map(|(p, n)| (p.as_str(), *n)).collect()
}

#[test]
fn iono_keeps_their_known_cards_in_their_deck_or_hand() {
    // Player 2 searches a MEE-1 into their hand, revealed; Player 1's Iono shuffles both
    // hands into the decks and each draws 1; Player 2 draws again, then reveals a MEE-1 by a
    // search (maybe the same one: still 1), then a second (2 at once).
    let search = |id: u32| {
        json!({ "type": "trigger", "player": 1, "card": 101, "changes": [
            { "type": "fromDeck", "player": 1, "cards": [{ "id": id, "card": "MEE-1" }],
              "to": { "zone": "hand" }, "seen": "all" }] })
    };
    let record = all_seeing(json!([
        search(102),
        { "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "draw", "player": 0, "cards": [{ "id": 2, "card": "PRE-9" }, { "id": 3, "card": "MEE-1" }] }] },
        // Iono (card 2, as a stand-in print).
        { "type": "playCard", "player": 0, "card": 2, "changes": [
            { "type": "move", "cards": [2], "to": { "zone": "discard" } },
            { "type": "toDeck", "cards": [3], "pos": "pool" },
            { "type": "toDeck", "cards": [102], "pos": "pool" },
            { "type": "shuffle", "player": 0 },
            { "type": "shuffle", "player": 1 },
            { "type": "draw", "player": 0, "cards": [{ "id": 4, "card": "MEE-1" }] },
            { "type": "draw", "player": 1, "cards": [{ "id": 103, "card": "PRE-9" }] }] },
        { "type": "trigger", "player": 1, "card": 101, "changes": [
            { "type": "draw", "player": 1, "cards": [{ "id": 104, "card": "MEE-1" }] }] },
        search(105),
        search(106)
    ]));
    let at = |node: usize| {
        let deck = deck_at(&record, Some(node), 0);
        (deck.in_deck_or_hand, deck.seen_this_game)
    };
    let one = vec![("MEE-1", 1)];
    let (in_deck, seen) = at(3);
    assert_eq!(
        (prints(&in_deck), prints(&seen)),
        (one.clone(), one.clone()),
        "searched"
    );
    for node in [4, 5, 6] {
        let (in_deck, seen) = at(node);
        assert_eq!(
            (prints(&in_deck), prints(&seen)),
            (one.clone(), one.clone()),
            "node {node}"
        );
    }
    let (in_deck, seen) = at(7);
    assert_eq!(
        (prints(&in_deck), prints(&seen)),
        (one.clone(), one),
        "revealed again"
    );
    let two = vec![("MEE-1", 2)];
    let (in_deck, seen) = at(8);
    assert_eq!(
        (prints(&in_deck), prints(&seen)),
        (two.clone(), two),
        "two at once"
    );
    // Player 2 saw none of Player 1's hand go into their deck.
    assert!(deck_at(&record, Some(8), 1).in_deck_or_hand.is_empty());
}

#[test]
fn two_prints_of_a_name_are_listed_apart() {
    // A record holds settled prints. Player 2 searches an Alakazam TWM-82 into their hand,
    // shuffles it back into their deck, then searches an Alakazam MEG-56: a different card,
    // so the TWM-82 is still in their deck or hand, and each print was seen once.
    let search = |id: u32, print: &str| {
        json!({ "type": "trigger", "player": 1, "card": 101, "changes": [
            { "type": "fromDeck", "player": 1, "cards": [{ "id": id, "card": print }],
              "to": { "zone": "hand" }, "seen": "all" }] })
    };
    let record = all_seeing_with(
        json!([["PRE-9", 6], ["TWM-82", 2], ["MEG-56", 2]]),
        json!([
            search(102, "TWM-82"),
            { "type": "trigger", "player": 1, "card": 101, "changes": [
                { "type": "toDeck", "cards": [102], "pos": "pool" },
                { "type": "shuffle", "player": 1 }] },
            search(103, "MEG-56")
        ]),
    );
    let deck = deck_at(&record, Some(5), 0);
    let both = vec![("MEG-56", 1), ("TWM-82", 1)];
    assert_eq!(prints(&deck.in_deck_or_hand), both);
    assert_eq!(prints(&deck.seen_this_game), both);
}

#[test]
fn seen_this_game_never_passes_the_four_copy_rule() {
    // Every real log: no more than 4 of a card by name (Basic Energy aside), and In their
    // deck or hand never more than Seen this game.
    let cards = cards();
    let logs = std::fs::read_dir("tests/fixtures/live").unwrap();
    let mut logs: Vec<String> = logs
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|f| f.strip_suffix(".deck.txt").map(str::to_string))
        .collect();
    logs.sort();
    for name in logs {
        let record = import_log(&name);
        let k = deck_at(&record, record.main_line_end(), 0);
        let (in_deck, seen) = their_deck(&k, &cards);
        for (card, &n) in &seen {
            assert!(n <= 4 || card.starts_with("Basic "), "{name}: {n} × {card}");
        }
        for (card, n) in &in_deck {
            assert!(n <= &seen[card], "{name}: {card}");
        }
    }
}
