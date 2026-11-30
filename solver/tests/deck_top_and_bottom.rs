//! Known deck top and bottom cards in the fold (ticket M5 05): a draw takes the known top
//! cards first, then the pool, and only when the pool has run out the known bottom cards, from
//! the top down. A shuffle returns them all to the pool.

use porytools_solver::game::{self, Record, State};
use serde_json::{Value, json};

/// A record from a small known deck (4 Fan Rotom, 4 Basic Grass Energy) and its actions.
fn small(actions: Value) -> Record {
    let record = json!({
        "format": "porytools-game", "version": 1, "viewpoint": "all", "source": "handwritten",
        "players": [{}, {}],
        "start": { "players": [
            { "deck": { "count": 8, "contents": [["PRE-9", 4], ["MEE-1", 4]] } },
            { "deck": { "count": 0 } }
        ] },
        "nodes": actions.as_array().unwrap().iter().map(|a| json!({ "action": a })).collect::<Vec<_>>(),
    });
    Record::from_json(&record.to_string()).unwrap_or_else(|e| panic!("{e}"))
}

fn end_state(record: &Record) -> State {
    game::fold(record, record.main_line_end()).unwrap_or_else(|e| panic!("{e}"))
}

/// Seven cards drawn (one Energy left in the pool), then Energy 5, 6 and 7 put on the bottom
/// in that order, top to bottom.
fn three_on_the_bottom() -> Vec<Value> {
    vec![
        json!({ "type": "openingHand", "player": 0, "changes": [{ "type": "draw", "player": 0, "cards": [
            { "id": 1, "card": "PRE-9" }, { "id": 2, "card": "PRE-9" }, { "id": 3, "card": "PRE-9" },
            { "id": 4, "card": "PRE-9" }, { "id": 5, "card": "MEE-1" }, { "id": 6, "card": "MEE-1" },
            { "id": 7, "card": "MEE-1" }] }] }),
        json!({ "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "toDeck", "cards": [5, 6, 7], "pos": "bottom" }] }),
    ]
}

fn then(mut actions: Vec<Value>, more: Value) -> Value {
    actions.push(more);
    Value::Array(actions)
}

#[test]
fn a_draw_past_the_pool_takes_the_upper_bottom_cards_in_order() {
    let record = small(then(
        three_on_the_bottom(),
        json!({ "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "draw", "player": 0, "cards": [{ "id": 8, "card": "MEE-1" }, { "id": 5 }, { "id": 6 }] }] }),
    ));
    assert!(game::check(&record).is_empty(), "{:?}", game::check(&record));
    let s = end_state(&record);
    let deck = &s.players[0].deck;
    assert_eq!((deck.count, deck.bottom.clone()), (0, vec![7]));
    assert!(s.players[0].hand.ends_with(&[8, 5, 6]));
}

#[test]
fn a_bottom_card_cannot_be_drawn_while_the_pool_has_cards() {
    let record = small(then(
        three_on_the_bottom(),
        json!({ "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "draw", "player": 0, "cards": [{ "id": 5 }] }] }),
    ));
    assert!(!game::check(&record).is_empty());
}

#[test]
fn bottom_cards_are_drawn_from_the_top_down() {
    let record = small(then(
        three_on_the_bottom(),
        json!({ "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "draw", "player": 0, "cards": [{ "id": 8, "card": "MEE-1" }, { "id": 6 }] }] }),
    ));
    assert!(!game::check(&record).is_empty());
}

#[test]
fn a_shuffle_returns_the_bottom_cards_to_the_pool() {
    let record = small(then(
        three_on_the_bottom(),
        json!({ "type": "trigger", "player": 0, "card": 1, "changes": [{ "type": "shuffle", "player": 0 }] }),
    ));
    let s = end_state(&record);
    let deck = &s.players[0].deck;
    assert!(deck.bottom.is_empty());
    assert_eq!(deck.count, 4);
    assert_eq!(deck.contents, Some(vec![("MEE-1".to_string(), 4)]));
    assert!(![5, 6, 7].iter().any(|id| s.cards.contains_key(id)));
}

#[test]
fn a_bottom_card_both_players_saw_keeps_its_identity_when_drawn_in_the_opponents_view() {
    let record = small(then(
        three_on_the_bottom(),
        json!({ "type": "trigger", "player": 0, "card": 1, "changes": [
            { "type": "reveal", "cards": { "5": "MEE-1" }, "to": "all" },
            { "type": "draw", "player": 0, "cards": [{ "id": 8, "card": "MEE-1" }, { "id": 5, "card": "MEE-1" }] }] }),
    ));
    let seen = game::project(&record, 1).unwrap();
    let s = end_state(&seen);
    assert_eq!(s.print_of(5), Some("MEE-1"));
    assert_eq!(s.print_of(8), None);
}
