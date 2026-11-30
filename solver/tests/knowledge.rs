//! Replay knowledge (`docs/replay-viewer.md`, "Knowledge"): record + node + viewer → what
//! that player knew, on real Live imports and hand-written all-seeing records.

use porytools_solver::card_data::Cards;
use porytools_solver::game::{self, ActionKind, ChangeKind, Knowledge, Record};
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
    let mut prints = std::collections::BTreeMap::new();
    for (i, node) in record.nodes.iter().enumerate() {
        // A played card leaves the hand at once, so name it from the state after its node.
        if let ActionKind::PlayCard { player: 0, card } = node.action.kind {
            let s = game::fold(record, Some(i)).unwrap();
            let print = s.print_of(card).or(end.print_of(card)).map(str::to_string);
            prints.insert(i, print);
        }
    }
    prints
        .into_iter()
        .filter(|(_, p)| {
            p.as_deref()
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == name)
        })
        .nth(n)
        .unwrap_or_else(|| panic!("no {name} #{n}"))
        .0
}

/// The names of a player's face-up prizes, sorted; `None` for each face-down one.
fn prize_names(k: &Knowledge, cards: &Cards, player: usize) -> Vec<Option<String>> {
    let mut names: Vec<_> = k.players[player]
        .prizes
        .iter()
        .map(|c| c.card.as_deref().map(|p| cards.of_print(p).unwrap().name.clone()))
        .collect();
    names.sort();
    names
}

fn face_down(n: usize) -> Vec<Option<String>> {
    vec![None; n]
}

#[test]
fn your_prizes_are_face_down_until_your_first_deck_search() {
    // flead-nszoro: the log shows you taking Thwackey, Lillie's Determination, Thwackey,
    // Dipplin and Sacred Ash; the sixth, never seen, is filled in as Switch. Your first deck
    // search is the Ultra Ball on your turn 1 (Lillie's Determination later is a draw).
    let record = import_log("flead-nszoro", &["MEG-130"]);
    let cards = cards();
    let search = nth_played(&record, &cards, "Ultra Ball", 0);
    for node in 0..search {
        let k = game::knowledge(&record, Some(node), 0).unwrap();
        let n = k.players[0].prizes.len();
        assert_eq!(prize_names(&k, &cards, 0), face_down(n), "node {node}");
    }
    let k = game::knowledge(&record, Some(search), 0).unwrap();
    let mut six: Vec<_> = [
        "Dipplin",
        "Lillie's Determination",
        "Sacred Ash",
        "Switch",
        "Thwackey",
        "Thwackey",
    ]
    .map(|n| Some(n.to_string()))
    .to_vec();
    six.sort();
    assert_eq!(prize_names(&k, &cards, 0), six);
    // Face up from then on, to the end.
    for node in search..record.nodes.len() {
        let k = game::knowledge(&record, Some(node), 0).unwrap();
        assert!(
            k.players[0].prizes.iter().all(|c| c.card.is_some()),
            "node {node}"
        );
    }
}

#[test]
fn the_opponents_prizes_stay_face_down() {
    let record = import_log("flead-nszoro", &["MEG-130"]);
    for node in 0..record.nodes.len() {
        let k = game::knowledge(&record, Some(node), 0).unwrap();
        assert!(
            k.players[1].prizes.iter().all(|c| c.card.is_none()),
            "node {node}"
        );
    }
}

#[test]
fn a_look_at_the_top_of_your_deck_is_not_a_deck_search() {
    // flead-nszoro's Bug Catching Set looks at the top 7: the import records no look at the
    // whole deck there, unlike its Ultra Ball.
    let record = import_log("flead-nszoro", &["MEG-130"]);
    let cards = cards();
    let looks = |node: usize| {
        record.nodes[node]
            .action
            .changes
            .iter()
            .any(|c| matches!(c.kind, ChangeKind::LookAtDeck { player: 0, .. }))
    };
    assert!(looks(nth_played(&record, &cards, "Ultra Ball", 0)));
    assert!(!looks(nth_played(&record, &cards, "Bug Catching Set", 0)));
}

#[test]
fn a_search_that_finds_nothing_is_a_deck_search() {
    // alakazam-igglybuff: a Poké Pad that found nothing ("- Player shuffled their deck."
    // only) still looked at the whole deck.
    let record = import_log("alakazam-igglybuff", &[]);
    let cards = cards();
    let log = read("tests/fixtures/live/alakazam-igglybuff.txt");
    // Which Poké Pad of yours it is: count those played before the empty one.
    let empty_line = log
        .lines()
        .collect::<Vec<_>>()
        .windows(2)
        .position(|w| w[0] == "Player played Poké Pad." && w[1] == "- Player shuffled their deck.")
        .expect("the empty Poké Pad");
    let before = log
        .lines()
        .take(empty_line)
        .filter(|l| *l == "Player played Poké Pad.")
        .count();
    let node = nth_played(&record, &cards, "Poké Pad", before);
    assert!(
        record.nodes[node]
            .action
            .changes
            .iter()
            .any(|c| matches!(c.kind, ChangeKind::LookAtDeck { player: 0, .. }))
    );
}

// --- All-seeing records ---

/// Both players set 2 prizes, then the given actions.
fn all_seeing(more: Value) -> Record {
    let mut nodes = vec![
        json!({ "type": "chooseFirst", "player": 0, "first": 0, "changes": [] }),
        json!({ "type": "setPrizes", "player": 0, "changes": [{ "type": "fromDeck", "player": 0,
            "cards": [{ "id": 1, "card": "PRE-9" }, { "id": 2, "card": "MEE-1" }],
            "to": { "zone": "prizes" } }] }),
        json!({ "type": "setPrizes", "player": 1, "changes": [{ "type": "fromDeck", "player": 1,
            "cards": [{ "id": 101, "card": "PRE-10" }, { "id": 102, "card": "MEE-1" }],
            "to": { "zone": "prizes" } }] }),
    ];
    nodes.extend(more.as_array().unwrap().iter().cloned());
    let record = json!({
        "format": "porytools-game", "version": 1, "viewpoint": "all", "source": "handwritten",
        "players": [{}, {}],
        "start": { "players": [
            { "deck": { "count": 10, "contents": [["PRE-9", 4], ["PRE-10", 2], ["MEE-1", 4]] } },
            { "deck": { "count": 10, "contents": [["PRE-9", 4], ["PRE-10", 2], ["MEE-1", 4]] } }
        ] },
        "nodes": nodes.into_iter().map(|a| json!({ "action": a })).collect::<Vec<_>>(),
    });
    let record = Record::from_json(&record.to_string()).unwrap();
    assert!(game::check(&record).is_empty(), "{:?}", game::check(&record));
    record
}

fn prints(k: &Knowledge, player: usize) -> Vec<Option<&str>> {
    k.players[player]
        .prizes
        .iter()
        .map(|c| c.card.as_deref())
        .collect()
}

#[test]
fn each_player_sees_their_own_prizes_after_their_search() {
    // Player 1 searches their deck for an Applin; Player 2 never searches.
    let record = all_seeing(json!([
        { "type": "playCard", "player": 0, "card": 3, "changes": [
            { "type": "fromDeck", "player": 0, "cards": [{ "id": 3, "card": "MEE-1" }], "to": { "zone": "hand" } }] },
        { "type": "trigger", "player": 0, "card": 3, "changes": [
            { "type": "lookAtDeck", "player": 0 },
            { "type": "fromDeck", "player": 0, "cards": [{ "id": 4, "card": "PRE-9" }], "to": { "zone": "hand" } },
            { "type": "shuffle", "player": 0 }] }
    ]));
    let before = game::knowledge(&record, Some(3), 0).unwrap();
    assert_eq!(prints(&before, 0), [None, None]);
    let after = game::knowledge(&record, Some(4), 0).unwrap();
    assert_eq!(prints(&after, 0), [Some("PRE-9"), Some("MEE-1")]);
    assert_eq!(prints(&after, 1), [None, None], "the opponent's prizes");
    let theirs = game::knowledge(&record, Some(4), 1).unwrap();
    assert_eq!(prints(&theirs, 1), [None, None], "Player 2 never searched");
    assert_eq!(prints(&theirs, 0), [None, None], "Player 1's prizes, to Player 2");
}

#[test]
fn a_search_finding_nothing_counts() {
    let record = all_seeing(json!([
        { "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "lookAtDeck", "player": 0 },
            { "type": "shuffle", "player": 0 }] }
    ]));
    let k = game::knowledge(&record, Some(3), 0).unwrap();
    assert_eq!(prints(&k, 0), [Some("PRE-9"), Some("MEE-1")]);
}

#[test]
fn a_look_at_the_top_cards_is_not_a_search() {
    // Like Pokégear 3.0: look at the top 7 (here 2), take one, shuffle the rest back.
    let record = all_seeing(json!([
        { "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "fromDeck", "player": 0, "cards": [{ "id": 5, "card": "PRE-9" }, { "id": 6, "card": "MEE-1" }], "to": { "zone": "pending" } },
            { "type": "move", "cards": [5], "to": { "zone": "hand" } },
            { "type": "toDeck", "cards": [6], "pos": "pool" },
            { "type": "shuffle", "player": 0 }] }
    ]));
    let k = game::knowledge(&record, Some(3), 0).unwrap();
    assert_eq!(prints(&k, 0), [None, None]);
}

#[test]
fn a_revealed_opponents_prize_is_face_up() {
    let record = all_seeing(json!([
        { "type": "trigger", "player": 1, "card": 101, "changes": [
            { "type": "reveal", "cards": { "101": "PRE-10" }, "to": "all" }] }
    ]));
    let k = game::knowledge(&record, Some(3), 0).unwrap();
    assert_eq!(prints(&k, 1), [Some("PRE-10"), None]);
}

// --- Both players ---

#[test]
fn both_players_shows_each_side_as_its_owner_knew_it() {
    // Player 1 searches their deck; Player 2 never does. Both players: Player 1's prizes face
    // up, Player 2's still face down (no one knew them), and each side whole as its owner's.
    let record = all_seeing(json!([
        { "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "lookAtDeck", "player": 0 },
            { "type": "shuffle", "player": 0 }] }
    ]));
    let both = |node| game::knowledge_for(&record, Some(node), game::Viewpoint::Both).unwrap();
    assert_eq!(prints(&both(2), 0), [None, None], "before the search");
    assert_eq!(prints(&both(2), 1), [None, None]);
    assert_eq!(prints(&both(3), 0), [Some("PRE-9"), Some("MEE-1")]);
    assert_eq!(prints(&both(3), 1), [None, None], "Player 2 never searched");
    for node in 0..record.nodes.len() {
        let [p1, _] = game::knowledge(&record, Some(node), 0).unwrap().players;
        let [_, p2] = game::knowledge(&record, Some(node), 1).unwrap().players;
        assert_eq!(both(node).players, [p1, p2], "node {node}");
    }
}

#[test]
fn both_players_needs_an_all_seeing_record() {
    let record = import_log("flead-nszoro", &["MEG-130"]);
    assert!(game::knowledge_for(&record, Some(0), game::Viewpoint::Both).is_err());
    assert_eq!(
        game::knowledge_for(&record, Some(0), game::Viewpoint::Player(0)).unwrap(),
        game::knowledge(&record, Some(0), 0).unwrap()
    );
}
