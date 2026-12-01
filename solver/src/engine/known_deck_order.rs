//! Draws from a deck with known top and bottom cards (ticket M5 05): the known top cards come
//! first with no chance, then the pool as a chance, then the known bottom cards from the top
//! down with no chance. Through the engine's seam (a record node plus a command gives actions),
//! with Dudunsparce's Run Away Draw (draw 3) and the draw for turn.

use crate::cards::testing::*;
use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
use crate::game::Id;
use crate::game::action::{ChangeKind, DeckPos};
use crate::game::record::Contents;

const DUNSPARCE: &str = "PRE-79";
const DUDUNSPARCE: &str = "PRE-80";
const PSYCHIC: &str = "MEE-5";

const HAND: [&str; 7] = [
    DUNSPARCE,
    DUNSPARCE,
    DUDUNSPARCE,
    PSYCHIC,
    PSYCHIC,
    PSYCHIC,
    PSYCHIC,
];

/// Going first, at your turn 2 after evolving your Benched Dunsparce into Dudunsparce, which
/// it returns. Your turn draws are both `draw`.
fn your_turn_2_evolved(deck: Contents, prizes: &[&str], draw: &str) -> (Session<'static>, Id) {
    let mut s = your_turn_1(deck, &HAND, 1, prizes, draw);
    next_turn(&mut s, draw);
    let onto = s.state().players[0].bench[0].stack[0];
    let card = in_hand(&s, DUDUNSPARCE)[0];
    s.submit(Command::Evolve { card, onto }).unwrap();
    (s, onto)
}

fn put_on_deck(s: &Session, cards: Vec<Id>, pos: DeckPos) -> Session<'static> {
    with_changes(s, vec![ChangeKind::ToDeck { cards, pos }])
}

/// The cards the last `draw` change of the record took, by ID, and the prints it named.
fn last_draw(s: &Session) -> Vec<(Id, Option<String>)> {
    let drawn = s
        .record()
        .nodes
        .iter()
        .rev()
        .flat_map(|n| n.action.changes.iter().rev())
        .find_map(|c| match &c.kind {
            ChangeKind::Draw { player: 0, cards } => Some(cards.clone()),
            _ => None,
        })
        .expect("a draw");
    drawn.into_iter().map(|c| (c.id, c.card)).collect()
}

#[test]
fn with_two_known_top_cards_a_draw_of_3_takes_both_then_one_from_the_pool_as_a_chance() {
    let deck = vec![
        (DUNSPARCE.into(), 4),
        (DUDUNSPARCE.into(), 4),
        (PSYCHIC.into(), 52),
    ];
    let (s, dudunsparce) = your_turn_2_evolved(deck, &[PSYCHIC; 6], PSYCHIC);
    let on_top = in_hand(&s, PSYCHIC)[..2].to_vec();
    let mut s = put_on_deck(&s, on_top.clone(), DeckPos::Top);
    let pool = s.state().players[0].deck.contents.clone().unwrap();

    s.submit(Command::UseAbility { pokemon: dudunsparce }).unwrap();
    assert_eq!(
        s.pause(),
        &Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 1 },
            pool,
            unknown: None,
        })
    );
    s.call(Outcome::Cards(prints(&[DUNSPARCE]))).unwrap();

    let drawn = last_draw(&s);
    assert_eq!(drawn.len(), 3);
    assert_eq!(drawn[..2].iter().map(|(id, _)| *id).collect::<Vec<_>>(), on_top);
    assert_eq!(drawn[2].1.as_deref(), Some(DUNSPARCE));
    assert_checks(&s);
}

/// 16 cards: 7 in hand, 6 prized and your draws for turns 1 and 2 leave 1 Psychic Energy in
/// the pool.
fn sixteen_cards() -> Contents {
    vec![
        (DUNSPARCE.into(), 4),
        (DUDUNSPARCE.into(), 4),
        (PSYCHIC.into(), 8),
    ]
}

const PRIZES: [&str; 6] = [PSYCHIC, PSYCHIC, PSYCHIC, DUNSPARCE, DUNSPARCE, DUDUNSPARCE];

#[test]
fn past_a_1_card_pool_a_draw_takes_the_upper_bottom_cards_with_no_chance_for_them() {
    let (s, dudunsparce) = your_turn_2_evolved(sixteen_cards(), &PRIZES, DUDUNSPARCE);
    let on_bottom = in_hand(&s, PSYCHIC)[..3].to_vec();
    let mut s = put_on_deck(&s, on_bottom.clone(), DeckPos::Bottom);
    assert_eq!(s.state().players[0].deck.count, 1);

    s.submit(Command::UseAbility { pokemon: dudunsparce }).unwrap();
    // The chance is for the pool card alone.
    assert_eq!(
        s.pause(),
        &Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 1 },
            pool: vec![(PSYCHIC.into(), 1)],
            unknown: None,
        })
    );
    s.call(Outcome::Cards(prints(&[PSYCHIC]))).unwrap();

    let drawn: Vec<Id> = last_draw(&s).into_iter().map(|(id, _)| id).collect();
    assert_eq!(drawn.len(), 3);
    assert!(!on_bottom.contains(&drawn[0]), "the pool card comes first");
    assert_eq!(drawn[1..], on_bottom[..2]);
    assert_checks(&s);
}

#[test]
fn a_shuffle_after_cards_were_put_on_the_bottom_returns_them_to_the_pool() {
    let (s, dudunsparce) = your_turn_2_evolved(sixteen_cards(), &PRIZES, DUDUNSPARCE);
    let on_bottom = in_hand(&s, PSYCHIC)[..3].to_vec();
    let mut s = put_on_deck(&s, on_bottom.clone(), DeckPos::Bottom);
    s.submit(Command::UseAbility { pokemon: dudunsparce }).unwrap();
    s.call(Outcome::Cards(prints(&[PSYCHIC]))).unwrap();

    // Run Away Draw shuffles Dudunsparce into the deck: the lowest card rejoins the pool.
    let deck = &s.state().players[0].deck;
    assert!(deck.bottom.is_empty());
    assert!(!s.state().cards.contains_key(&on_bottom[2]));
    let psychic = deck.contents.as_ref().unwrap().iter().find(|(p, _)| p == PSYCHIC);
    assert_eq!(psychic.map(|(_, n)| *n), Some(1));
    assert_checks(&s);
}

#[test]
fn with_an_empty_pool_the_draw_for_turn_takes_the_upper_bottom_card_with_no_chance() {
    // 15 cards: the pool is empty at your turn 2.
    let deck = vec![
        (DUNSPARCE.into(), 4),
        (DUDUNSPARCE.into(), 4),
        (PSYCHIC.into(), 7),
    ];
    let prizes = [PSYCHIC, PSYCHIC, PSYCHIC, DUNSPARCE, DUNSPARCE, DUDUNSPARCE];
    let (s, _) = your_turn_2_evolved(deck, &prizes, DUDUNSPARCE);
    assert_eq!(s.state().players[0].deck.size(), 0);
    let on_bottom = in_hand(&s, PSYCHIC)[..2].to_vec();
    let mut s = put_on_deck(&s, on_bottom.clone(), DeckPos::Bottom);

    s.submit(Command::EndTurn).unwrap();

    assert_eq!(s.pause(), &Pause::Commands(0));
    let drawn: Vec<Id> = last_draw(&s).into_iter().map(|(id, _)| id).collect();
    assert_eq!(drawn, on_bottom[..1]);
    assert_eq!(s.state().players[0].deck.bottom, on_bottom[1..]);
    assert_checks(&s);
}
