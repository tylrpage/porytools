//! Small boards for the card files' tests: a game against the passive opponent, built with
//! called outcomes up to your first turn's commands.

use crate::card_data::Cards;
use crate::engine::{Command, Opponent, Outcome, Pause, Pick, Session};
use crate::game::action::{ChangeKind, Coin};
use crate::game::record::Contents;
use crate::game::{Id, Print};

/// The whole card data, read once per test and kept for the test's run.
pub fn cards() -> &'static Cards {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../web/public/data/cards.json");
    let json = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Box::leak(Box::new(Cards::from_json(&json).unwrap()))
}

pub fn prints(list: &[&str]) -> Vec<Print> {
    list.iter().map(|p| p.to_string()).collect()
}

/// A session at your first turn's commands, going first: your deck is `deck` and your opening
/// hand `hand`, with its first card as your Active and the next `bench` on your Bench; your
/// prizes are `prizes`, and you draw `draw`.
pub fn your_turn_1(
    deck: Contents,
    hand: &[&str],
    bench: usize,
    prizes: &[&str],
    draw: &str,
) -> Session<'static> {
    let mut s = Session::new_game(cards(), deck, Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(0)]).unwrap();
    s.call(Outcome::Cards(prints(hand))).unwrap();
    let dealt = s.state().players[0].hand.clone();
    s.submit(Command::PlaceStart {
        active: Some(dealt[0]),
        bench: dealt[1..=bench].to_vec(),
    })
    .unwrap();
    s.call(Outcome::Cards(prints(prizes))).unwrap();
    s.call(Outcome::Cards(prints(&[draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// Your hand's cards of a print, in hand order.
pub fn in_hand(s: &Session, print: &str) -> Vec<Id> {
    let state = s.state();
    state.players[0]
        .hand
        .iter()
        .copied()
        .filter(|&id| state.print_of(id) == Some(print))
        .collect()
}

/// The changes of the last node of the record.
pub fn last_changes(s: &Session) -> Vec<ChangeKind> {
    let node = s.record().nodes.last().expect("a node");
    node.action.changes.iter().map(|c| c.kind.clone()).collect()
}

/// Fails unless the session's record folds with no consistency errors.
pub fn assert_checks(s: &Session) {
    let errors = crate::game::check(s.record());
    assert!(errors.is_empty(), "{errors:?}");
}
