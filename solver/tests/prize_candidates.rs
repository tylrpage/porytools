//! Your deck and prize lists (`docs/replay-viewer.md`, "Knowledge"; the prize candidates
//! query): record + node + viewer → Known in your deck, Not seen yet and the deck / prize
//! split, on real Live imports and hand-written all-seeing records.

use std::collections::BTreeMap;

use porytools_solver::card_data::Cards;
use porytools_solver::game::{self, ActionKind, Knowledge, Record};
use porytools_solver::import::{self, ImportInput};
use serde_json::{Value, json};

mod common;
use common::{answer_all, cards, decklist, read};

/// A Live log imported with its decklist, every question answered with the record's pick.
fn import_log(name: &str, prizes: &[&str]) -> Record {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let cards = cards();
    let mut input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        prizes: prizes.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    };
    let r = import::import(&log, &cards, &input);
    input.answers = answer_all(&r);
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None, "{name}");
    r.record
}

/// The node of the `n`-th (0-based) card of this name you played.
fn nth_played(record: &Record, cards: &Cards, name: &str, n: usize) -> usize {
    let end = game::fold(record, record.main_line_end()).unwrap();
    (0..record.nodes.len())
        .filter(|&i| {
            let ActionKind::PlayCard { player: 0, card } = record.nodes[i].action.kind else {
                return false;
            };
            let s = game::fold(record, Some(i)).unwrap();
            s.print_of(card)
                .or(end.print_of(card))
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == name)
        })
        .nth(n)
        .unwrap_or_else(|| panic!("no {name} #{n}"))
}

/// The first node of this kind.
fn first(record: &Record, f: impl Fn(&ActionKind) -> bool) -> usize {
    (0..record.nodes.len())
        .find(|&i| f(&record.nodes[i].action.kind))
        .unwrap()
}

/// A group as card name → count.
fn names(cards: &Cards, group: &[(String, u32)]) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for (print, n) in group {
        *out.entry(cards.of_print(print).unwrap().name.clone())
            .or_default() += n;
    }
    out
}

fn total(group: &[(String, u32)]) -> u32 {
    group.iter().map(|(_, n)| n).sum()
}

fn own(k: &Knowledge, player: usize) -> &game::knowledge::OwnDeck {
    k.players[player]
        .own_deck
        .as_ref()
        .expect("the viewer's own deck")
}

// --- mlucario-ceruledge: you go second; opening hand Air Balloon, Meowth ex, Lillie's
// Determination, Basic Fighting Energy, Fighting Gong, Solrock, Gravity Mountain. Turn 1:
// draw Lunatone; Lillie's Determination shuffles Air Balloon, Meowth ex, Fighting Gong and
// Gravity Mountain in and draws 8 (Ultra Ball, Mega Lucario ex, Ultra Ball, Meowth ex,
// Boss's Orders, Hariyama, Basic Fighting Energy, Premium Power Pro); later an Ultra Ball,
// your first deck search.

/// The log names the four prizes you took; the other two are filled in as Basic Fighting Energy.
const FILLED: &[&str] = &["MEE-14", "MEE-14"];

#[test]
fn at_the_start_your_deck_is_all_not_seen_yet() {
    let record = import_log("mlucario-ceruledge", FILLED);
    let cards = cards();
    // Both players' prizes set: 60 - 7 in hand = 53 cards, 47 in the deck and 6 prizes.
    let set = first(&record, |k| matches!(k, ActionKind::RevealStart));
    let k = game::knowledge(&record, Some(set), 0).unwrap();
    let d = own(&k, 0);
    assert!(d.known_in_deck.is_empty());
    assert_eq!(total(&d.not_seen_yet), 53);
    assert_eq!((d.split_deck, d.split_prizes), (47, 6));
    let nsy = names(&cards, &d.not_seen_yet);
    assert_eq!(nsy.get("Meowth ex"), None, "the only Meowth ex is in your hand");
    assert_eq!(nsy["Solrock"], 2);
    assert_eq!(nsy["Basic Fighting Energy"], 10);
    // The filled-in prizes don't show by subtraction: every one of them is still Not seen yet.
    let truth = game::fold(&record, Some(set)).unwrap();
    let mut prized: BTreeMap<String, u32> = BTreeMap::new();
    for &id in &truth.players[0].prizes {
        let name = &cards.of_print(truth.print_of(id).unwrap()).unwrap().name;
        *prized.entry(name.clone()).or_default() += 1;
    }
    for (name, n) in prized {
        assert!(nsy[&name] >= n, "{name}");
    }
}

#[test]
fn after_your_first_deck_search_unknown_prizes_are_in_your_deck_or_prizes() {
    // Two prizes never taken and not filled in: you saw them, but the record doesn't know
    // which two of the other cards they are. Nothing is Not seen yet any more; those cards
    // are In your deck or prizes, beside the cards known in the deck.
    let record = import_log("mlucario-ceruledge", &[]);
    let cards = cards();
    let search = nth_played(&record, &cards, "Ultra Ball", 0);
    let k = game::knowledge(&record, Some(search), 0).unwrap();
    let d = own(&k, 0);
    assert!(d.not_seen_yet.is_empty());
    // Lunar Cycle (Basic Fighting Energy, Solrock, Boss's Orders) and the Ultra Ball (Riolu)
    // drew none of the cards Lillie's Determination shuffled in.
    assert_eq!(
        names(&cards, &d.known_in_deck),
        BTreeMap::from([
            ("Air Balloon".to_string(), 1),
            ("Fighting Gong".to_string(), 1),
            ("Gravity Mountain".to_string(), 1),
        ])
    );
    // 38 in the deck and 2 unknown prizes.
    assert_eq!(total(&d.in_deck_or_prizes), 37);
    assert_eq!((d.split_deck, d.split_prizes), (35, 2));
}

#[test]
fn your_turn_2_attack_with_unknown_prizes_lists_your_deck_or_prizes() {
    // Turn 2, at Cosmic Beam: Meowth ex found Lillie's Determination, the second Ultra Ball
    // Riolu; Lillie's Determination shuffled in Mega Lucario ex, Boss's Orders, Hariyama and
    // Boss's Orders and drew 8 (a Boss's Orders and Air Balloon, Gravity Mountain among
    // them); Lunar Cycle drew Poké Pad, Mega Lucario ex, Judge; Poké Pad found Makuhita.
    // 27 cards are out of your deck and prizes: 33 left. The log names 4 prizes (taken
    // later: Hariyama, Riolu, Ultra Ball, Basic Fighting Energy), never the other 2.
    let record = import_log("mlucario-ceruledge", &[]);
    let cards = cards();
    let second_ball = nth_played(&record, &cards, "Ultra Ball", 1);
    let attack = (second_ball..record.nodes.len())
        .find(|&i| matches!(record.nodes[i].action.kind, ActionKind::Attack { player: 0, .. }))
        .unwrap();
    let k = game::knowledge(&record, Some(attack), 0).unwrap();
    let d = own(&k, 0);
    assert!(d.not_seen_yet.is_empty());
    // Shuffled in and not drawn since (one Boss's Orders was drawn: it may have been either).
    assert_eq!(
        names(&cards, &d.known_in_deck),
        BTreeMap::from([
            ("Boss's Orders".to_string(), 1),
            ("Fighting Gong".to_string(), 1),
            ("Hariyama".to_string(), 1),
        ])
    );
    assert_eq!(total(&d.in_deck_or_prizes), 26);
    assert_eq!((d.split_deck, d.split_prizes), (24, 2));
    let either = names(&cards, &d.in_deck_or_prizes);
    assert_eq!(either["Basic Fighting Energy"], 5);
    assert_eq!(either["Mega Lucario ex"], 2);
    assert_eq!(either.get("Solrock"), None);
    // Your prizes: 4 face up, 2 the log never names.
    let prizes = &k.players[0].prizes;
    assert_eq!(prizes.len(), 6);
    let mut up: Vec<&str> = prizes
        .iter()
        .filter_map(|c| c.card.as_deref())
        .map(|p| cards.of_print(p).unwrap().name.as_str())
        .collect();
    up.sort();
    assert_eq!(up, ["Basic Fighting Energy", "Hariyama", "Riolu", "Ultra Ball"]);
}

#[test]
fn cards_shuffled_back_from_your_hand_are_known_in_your_deck() {
    let record = import_log("mlucario-ceruledge", FILLED);
    let cards = cards();
    let lillie = nth_played(&record, &cards, "Lillie's Determination", 0);
    let k = game::knowledge(&record, Some(lillie), 0).unwrap();
    let d = own(&k, 0);
    // Meowth ex went in and came back out: no other copy, so it's gone from both groups.
    assert_eq!(
        names(&cards, &d.known_in_deck),
        BTreeMap::from([
            ("Air Balloon".to_string(), 1),
            ("Fighting Gong".to_string(), 1),
            ("Gravity Mountain".to_string(), 1),
        ])
    );
    // 60 - 8 (opening hand, Lunatone) + 4 - 8 = 48 in the deck or prizes; 3 known.
    assert_eq!(total(&d.not_seen_yet), 45);
    assert_eq!((d.split_deck, d.split_prizes), (39, 6));
}

#[test]
fn after_your_first_deck_search_the_deck_is_known() {
    let record = import_log("mlucario-ceruledge", FILLED);
    let cards = cards();
    let search = nth_played(&record, &cards, "Ultra Ball", 0);
    let before = game::knowledge(&record, Some(search - 1), 0).unwrap();
    assert!(!own(&before, 0).not_seen_yet.is_empty());
    let k = game::knowledge(&record, Some(search), 0).unwrap();
    let d = own(&k, 0);
    assert!(d.not_seen_yet.is_empty());
    assert_eq!((d.split_deck, d.split_prizes), (0, 0));
    // 48 - 3 (Lunar Cycle) - 1 (Riolu) - 6 prizes = 38 in the deck.
    assert_eq!(total(&d.known_in_deck), 38);
    // The deck and the face-up prizes together are the cards not seen elsewhere.
    let mut both = names(&cards, &d.known_in_deck);
    for c in &k.players[0].prizes {
        let name = &cards.of_print(c.card.as_deref().unwrap()).unwrap().name;
        *both.entry(name.clone()).or_default() += 1;
    }
    // Before the search, both groups (deck and prizes), less the Riolu the Ultra Ball took.
    let mut expected = names(&cards, &own(&before, 0).not_seen_yet);
    for (name, n) in names(&cards, &own(&before, 0).known_in_deck) {
        *expected.entry(name).or_default() += n;
    }
    *expected.get_mut("Riolu").unwrap() -= 1;
    expected.retain(|_, n| *n > 0);
    assert_eq!(both, expected);
}

#[test]
fn the_opponents_side_has_no_own_deck_groups() {
    let record = import_log("mlucario-ceruledge", FILLED);
    let k = game::knowledge(&record, Some(5), 0).unwrap();
    assert_eq!(k.players[1].own_deck, None);
}

// --- All-seeing records ---

/// Both players set 2 prizes out of a 10-card deck (4 Applin, 2 Boss's Orders, 4 Grass
/// Energy), then the given actions (node 3 on).
fn all_seeing(prizes: [&str; 2], more: Value) -> Record {
    let mut nodes = vec![
        json!({ "type": "chooseFirst", "player": 0, "first": 0, "changes": [] }),
        json!({ "type": "setPrizes", "player": 0, "changes": [{ "type": "fromDeck", "player": 0,
            "cards": [{ "id": 1, "card": prizes[0] }, { "id": 2, "card": prizes[1] }],
            "to": { "zone": "prizes" } }] }),
        json!({ "type": "setPrizes", "player": 1, "changes": [{ "type": "fromDeck", "player": 1,
            "cards": [{ "id": 101, "card": "PRE-9" }, { "id": 102, "card": "MEE-1" }],
            "to": { "zone": "prizes" } }] }),
    ];
    nodes.extend(more.as_array().unwrap().iter().cloned());
    let deck = json!({ "count": 10, "contents": [["PRE-9", 4], ["PAL-172", 2], ["MEE-1", 4]] });
    let record = json!({
        "format": "porytools-game", "version": 1, "viewpoint": "all", "source": "handwritten",
        "players": [{}, {}],
        "start": { "players": [{ "deck": deck }, { "deck": deck }] },
        "nodes": nodes.into_iter().map(|a| json!({ "action": a })).collect::<Vec<_>>(),
    });
    let record = Record::from_json(&record.to_string()).unwrap();
    assert!(game::check(&record).is_empty(), "{:?}", game::check(&record));
    record
}

fn group(g: &[(String, u32)]) -> BTreeMap<&str, u32> {
    g.iter().map(|(p, n)| (p.as_str(), *n)).collect()
}

const BOSS: &str = "PAL-172";

#[test]
fn drawing_a_card_known_in_your_deck_may_have_drawn_the_unseen_copy() {
    // One Boss's Orders drawn and shuffled back; the other could be a prize (it isn't, here:
    // the prizes are Applin and Grass Energy). Drawing a Boss's Orders may have drawn either,
    // so the one left could still be a prize.
    let record = all_seeing(
        ["PRE-9", "MEE-1"],
        json!([
            { "type": "trigger", "player": 0, "card": 1, "changes": [
                { "type": "draw", "player": 0, "cards": [{ "id": 3, "card": BOSS }] }] },
            { "type": "trigger", "player": 0, "card": 1, "changes": [
                { "type": "toDeck", "cards": [3], "pos": "pool" },
                { "type": "shuffle", "player": 0 }] },
            { "type": "trigger", "player": 0, "card": 1, "changes": [
                { "type": "draw", "player": 0, "cards": [{ "id": 4, "card": BOSS }] }] }
        ]),
    );
    let k = game::knowledge(&record, Some(4), 0).unwrap();
    let d = own(&k, 0);
    assert_eq!(group(&d.known_in_deck), BTreeMap::from([(BOSS, 1)]));
    assert_eq!(group(&d.not_seen_yet)[BOSS], 1);
    assert_eq!(total(&d.not_seen_yet), 9);
    assert_eq!((d.split_deck, d.split_prizes), (7, 2));

    let k = game::knowledge(&record, Some(5), 0).unwrap();
    let d = own(&k, 0);
    assert!(d.known_in_deck.is_empty());
    assert_eq!(group(&d.not_seen_yet)[BOSS], 1);
    assert_eq!(total(&d.not_seen_yet), 9);
    assert_eq!((d.split_deck, d.split_prizes), (7, 2));
}

#[test]
fn drawing_the_only_copy_left_of_a_known_card_leaves_the_rest_known() {
    // Both Boss's Orders drawn and shuffled back: neither can be a prize. Drawing one leaves
    // the other known in the deck.
    let record = all_seeing(
        ["PRE-9", "MEE-1"],
        json!([
            { "type": "trigger", "player": 0, "card": 1, "changes": [
                { "type": "draw", "player": 0, "cards": [{ "id": 3, "card": BOSS }, { "id": 4, "card": BOSS }] }] },
            { "type": "trigger", "player": 0, "card": 1, "changes": [
                { "type": "toDeck", "cards": [3, 4], "pos": "pool" },
                { "type": "shuffle", "player": 0 }] },
            { "type": "trigger", "player": 0, "card": 1, "changes": [
                { "type": "draw", "player": 0, "cards": [{ "id": 5, "card": BOSS }] }] }
        ]),
    );
    let k = game::knowledge(&record, Some(5), 0).unwrap();
    let d = own(&k, 0);
    assert_eq!(group(&d.known_in_deck), BTreeMap::from([(BOSS, 1)]));
    assert_eq!(group(&d.not_seen_yet).get(BOSS), None);
}

#[test]
fn taking_a_prize_leaves_not_seen_yet_and_updates_the_split() {
    let record = all_seeing(
        ["PRE-9", "MEE-1"],
        json!([
            { "type": "takePrizes", "player": 0, "count": 1, "changes": [
                { "type": "move", "cards": [1], "to": { "zone": "hand" } }] }
        ]),
    );
    let before = game::knowledge(&record, Some(2), 0).unwrap();
    let d = own(&before, 0);
    assert_eq!(
        group(&d.not_seen_yet),
        BTreeMap::from([("PRE-9", 4), (BOSS, 2), ("MEE-1", 4)])
    );
    assert_eq!((d.split_deck, d.split_prizes), (8, 2));
    let after = game::knowledge(&record, Some(3), 0).unwrap();
    let d = own(&after, 0);
    assert_eq!(
        group(&d.not_seen_yet),
        BTreeMap::from([("PRE-9", 3), (BOSS, 2), ("MEE-1", 4)])
    );
    assert_eq!((d.split_deck, d.split_prizes), (8, 1));
}

#[test]
fn cards_put_back_before_the_prizes_are_set_could_be_prizes() {
    // A mulligan's hand shuffled back before the prizes are set out isn't known in the deck.
    let record = Record::from_json(
        &json!({
            "format": "porytools-game", "version": 1, "viewpoint": "all", "source": "handwritten",
            "players": [{}, {}],
            "start": { "players": [
                { "deck": { "count": 10, "contents": [["PRE-9", 4], [BOSS, 2], ["MEE-1", 4]] } },
                { "deck": { "count": 10, "contents": [["PRE-9", 4], [BOSS, 2], ["MEE-1", 4]] } }
            ] },
            "nodes": [
                { "action": { "type": "chooseFirst", "player": 0, "first": 0, "changes": [] } },
                { "action": { "type": "trigger", "player": 0, "card": 1, "changes": [
                    { "type": "draw", "player": 0, "cards": [{ "id": 1, "card": BOSS }] },
                    { "type": "toDeck", "cards": [1], "pos": "pool" },
                    { "type": "shuffle", "player": 0 }] } },
                { "action": { "type": "setPrizes", "player": 0, "changes": [{ "type": "fromDeck", "player": 0,
                    "cards": [{ "id": 2, "card": "PRE-9" }, { "id": 3, "card": "MEE-1" }],
                    "to": { "zone": "prizes" } }] } }
            ]
        })
        .to_string(),
    )
    .unwrap();
    assert!(game::check(&record).is_empty(), "{:?}", game::check(&record));
    let k = game::knowledge(&record, Some(2), 0).unwrap();
    let d = own(&k, 0);
    assert!(d.known_in_deck.is_empty());
    assert_eq!(group(&d.not_seen_yet)[BOSS], 2);
}
