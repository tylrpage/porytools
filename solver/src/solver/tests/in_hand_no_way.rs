//! The no-way line for In hand (ticket M6b 22, `docs/solver.md`, "No way, for In hand"): a 0%
//! In hand goal names its piece like the others when no way is left at all (every copy prized
//! or discarded and nothing takes it back), never when the line rules merely found nothing.
//! Each board's odds are checked against the reference search's.
//!
//! The cards, from their text: Solrock (MEG-75), a Basic with no Ability; Rare Candy (an
//! Item); the test-only Item Search Item: "Search your deck for an Item card, reveal it, and
//! put it into your hand. Then, shuffle your deck."; Night Stretcher (ASC-196): "Put a Pokémon
//! or a Basic Energy card from your discard pile into your hand."; Poké Pad, played first,
//! finds nothing, so the prizes are known.

use super::can_attack::{add, checked, decklist, lucario, no_way_of};
use super::in_play_piece::{RARE_CANDY, board, in_hand_of};
use super::inert::{SOLROCK, SWITCH, play_first};
use super::*;
use crate::cards::testing::in_hand as hand_ids;
use crate::cards::testing::{ITEM_SEARCH_ITEM, with_in_discard};
use crate::solver::{NoWay, Piece};

const NIGHT_STRETCHER: &str = "ASC-196";

fn solrock_no_way() -> Option<NoWay> {
    Some(NoWay {
        name: "Solrock".into(),
        part: 0,
        piece: Piece::InHand { count: 1 },
    })
}

/// `board` with its one Solrock moved from the hand to the discard pile.
fn solrock_discarded(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut with = vec![SOLROCK];
    with.extend_from_slice(hand);
    let s = board(RIOLU, &with, deck);
    let solrock = hand_ids(&s, SOLROCK)[0];
    with_in_discard(&s, &[solrock])
}

#[test]
fn every_solrock_in_the_discard_pile_with_nothing_to_take_it_back_names_the_piece() {
    let s = solrock_discarded(&[], &[]);
    let (odds, answer) = checked(&s, &in_hand_of(SOLROCK, 1));
    assert_eq!(odds, 0.0);
    assert_eq!(no_way_of(&answer), solrock_no_way());
}

#[test]
fn every_solrock_prized_names_the_piece() {
    // The one Solrock is a prize, known after the Poké Pad.
    let mut list = Vec::new();
    add(&mut list, &[RIOLU, POKE_PAD, SOLROCK]);
    let opening = [RIOLU, POKE_PAD, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA];
    let prizes = [SOLROCK, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &prizes, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    let (odds, answer) = checked(&s, &in_hand_of(SOLROCK, 1));
    assert_eq!(odds, 0.0);
    assert_eq!(no_way_of(&answer), solrock_no_way());
}

#[test]
fn a_card_that_takes_solrock_back_is_a_way() {
    // Night Stretcher, in the hand, takes the Solrock back: 100%, the reference search's (the
    // getting rules play it since M6b 28), and the piece isn't named.
    let s = solrock_discarded(&[NIGHT_STRETCHER], &[]);
    let (odds, answer) = checked(&s, &in_hand_of(SOLROCK, 1));
    assert_eq!(odds, 1.0);
    assert_eq!(no_way_of(&answer), None);
}

#[test]
fn a_zero_the_line_rules_find_names_nothing() {
    // Two Rare Candy in the deck and one Item Search Item: it finds one, and nothing draws.
    // A way is left (both are outside the prizes and a search finds them), so 0% isn't named.
    let s = board(RIOLU, &[ITEM_SEARCH_ITEM], &[(RARE_CANDY, 2)]);
    let (odds, answer) = checked(&s, &in_hand_of(RARE_CANDY, 2));
    assert_eq!(odds, 0.0);
    assert_eq!(no_way_of(&answer), None);
}

#[test]
fn an_in_hand_part_with_no_way_names_it_in_an_and() {
    // Mega Brave has its line (Switch and the attachment); the one Solrock is discarded.
    let s = lucario(1, &[SWITCH, SOLROCK], &[]);
    let solrock = hand_ids(&s, SOLROCK)[0];
    let s = with_in_discard(&s, &[solrock]);
    let goal = Goal::And {
        parts: vec![
            super::can_attack::can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
            in_hand_of(SOLROCK, 1),
        ],
    };
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 0.0);
    // The goal's second part.
    let second = solrock_no_way().map(|no_way| NoWay { part: 1, ..no_way });
    assert_eq!(no_way_of(&answer), second);
}

#[test]
fn two_solrock_with_one_left_names_the_count() {
    // One Solrock in the hand, the other discarded: 2 in hand has no way.
    let s = board(RIOLU, &[SOLROCK, SOLROCK], &[]);
    let solrock = hand_ids(&s, SOLROCK)[0];
    let s = with_in_discard(&s, &[solrock]);
    let (odds, answer) = checked(&s, &in_hand_of(SOLROCK, 2));
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Solrock".into(),
            part: 0,
            piece: Piece::InHand { count: 2 },
        })
    );
}

#[test]
fn an_in_hand_group_part_names_its_part() {
    // M6b 45: Solrock or Makuhita, both discarded and none left: named by the goal's part, the
    // second of the `and`.
    let s = lucario(1, &[SWITCH, SOLROCK, MAKUHITA], &[]);
    let gone = [hand_ids(&s, SOLROCK)[0], hand_ids(&s, MAKUHITA)[0]];
    let s = with_in_discard(&s, &gone);
    let group = Goal::InHand {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![SOLROCK.into(), MAKUHITA.into()],
        },
        at_least: 1,
    };
    let goal = Goal::And {
        parts: vec![
            super::can_attack::can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
            group,
        ],
    };
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Solrock or Makuhita".into(),
            part: 1,
            piece: Piece::InHand { count: 1 },
        })
    );
}
