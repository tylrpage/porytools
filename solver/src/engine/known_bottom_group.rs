//! Draws that reach a group of known bottom cards with no order inside (a hand shuffled onto
//! the bottom, Special Red Card's; issue #45): which of its cards a draw takes is a chance,
//! by print, not the first one listed. Through the engine's seam, with Dudunsparce's Run Away
//! Draw (draw 3, then Dudunsparce shuffles into the deck) and the draw for turn.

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

const PRIZES: [&str; 6] = [PSYCHIC, PSYCHIC, PSYCHIC, DUNSPARCE, DUNSPARCE, DUDUNSPARCE];

/// Going first, at your turn 2 after evolving your Benched Dunsparce into Dudunsparce (drawn
/// for both turns, so 2 more are in hand). Then 2 Psychic Energy and a Dudunsparce from the
/// hand go on the bottom as one group, listed in that order.
fn group_on_the_bottom(deck: Contents) -> (Session<'static>, Id, Vec<Id>) {
    let mut s = your_turn_1(deck, &HAND, 1, &PRIZES, DUDUNSPARCE);
    next_turn(&mut s, DUDUNSPARCE);
    let onto = s.state().players[0].bench[0].stack[0];
    let card = in_hand(&s, DUDUNSPARCE)[0];
    s.submit(Command::Evolve { card, onto }).unwrap();
    let mut group = in_hand(&s, PSYCHIC)[..2].to_vec();
    group.push(in_hand(&s, DUDUNSPARCE)[0]);
    let s = with_changes(
        &s,
        vec![ChangeKind::ToDeck {
            cards: group.clone(),
            pos: DeckPos::BottomGroup,
        }],
    );
    (s, onto, group)
}

/// The cards the last `draw` change of the record took, by ID.
fn last_draw(s: &Session) -> Vec<Id> {
    s.record()
        .nodes
        .iter()
        .rev()
        .flat_map(|n| n.action.changes.iter().rev())
        .find_map(|c| match &c.kind {
            ChangeKind::Draw { player: 0, cards } => Some(cards.iter().map(|c| c.id).collect()),
            _ => None,
        })
        .expect("a draw")
}

fn group_chance(count: u32) -> Pause {
    Pause::Chance(Chance {
        kind: ChanceKind::Cards { player: 0, count },
        pool: vec![(PSYCHIC.into(), 2), (DUDUNSPARCE.into(), 1)],
        unknown: None,
    })
}

#[test]
fn with_an_empty_pool_the_draw_for_turn_takes_any_card_of_the_group_as_a_chance() {
    // 15 cards: the pool is empty at your turn 2.
    let deck = vec![
        (DUNSPARCE.into(), 4),
        (DUDUNSPARCE.into(), 4),
        (PSYCHIC.into(), 7),
    ];
    let (mut s, _, group) = group_on_the_bottom(deck);
    assert_eq!(s.state().players[0].deck.count, 0);

    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.pause(), &group_chance(1));
    // The Dudunsparce, listed last.
    s.call(Outcome::Cards(prints(&[DUDUNSPARCE]))).unwrap();

    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(last_draw(&s), [group[2]]);
    let deck = &s.state().players[0].deck;
    assert_eq!(deck.bottom, group[..2]);
    assert_eq!(deck.bottom_groups, [2]);
    assert_checks(&s);
}

#[test]
fn past_a_1_card_pool_a_draw_of_3_takes_2_of_the_group_as_a_second_chance() {
    // 16 cards: 1 Psychic Energy left in the pool.
    let deck = vec![
        (DUNSPARCE.into(), 4),
        (DUDUNSPARCE.into(), 4),
        (PSYCHIC.into(), 8),
    ];
    let (mut s, dudunsparce, group) = group_on_the_bottom(deck);
    assert_eq!(s.state().players[0].deck.count, 1);

    s.submit(Command::UseAbility { pokemon: dudunsparce }).unwrap();
    // The pool's card first.
    assert_eq!(
        s.pause(),
        &Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 1 },
            pool: vec![(PSYCHIC.into(), 1)],
            unknown: None,
        })
    );
    s.call(Outcome::Cards(prints(&[PSYCHIC]))).unwrap();
    assert_eq!(s.pause(), &group_chance(2));
    s.call(Outcome::Cards(prints(&[DUDUNSPARCE, PSYCHIC]))).unwrap();

    let drawn = last_draw(&s);
    assert_eq!(drawn.len(), 3);
    assert!(!group.contains(&drawn[0]), "the pool card comes first");
    assert_eq!(drawn[1..], [group[2], group[0]]);
    // Run Away Draw then shuffles Dudunsparce in, which returns the rest to the pool.
    assert!(s.state().players[0].deck.bottom.is_empty());
    assert_checks(&s);
}

#[test]
fn a_draw_that_takes_the_whole_group_has_no_chance_for_it() {
    // 15 cards: the pool is empty, so Run Away Draw's 3 are the group.
    let deck = vec![
        (DUNSPARCE.into(), 4),
        (DUDUNSPARCE.into(), 4),
        (PSYCHIC.into(), 7),
    ];
    let (mut s, dudunsparce, mut group) = group_on_the_bottom(deck);

    s.submit(Command::UseAbility { pokemon: dudunsparce }).unwrap();

    assert_eq!(s.pause(), &Pause::Commands(0));
    let mut drawn = last_draw(&s);
    drawn.sort();
    group.sort();
    assert_eq!(drawn, group);
    // Only the shuffled-in Dudunsparce and Dunsparce are left.
    assert_eq!(s.state().players[0].deck.size(), 2);
    assert_checks(&s);
}
