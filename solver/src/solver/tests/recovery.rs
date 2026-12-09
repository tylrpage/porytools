//! A search from the discard pile into the hand as a getting rule (ticket M6b 28,
//! `docs/solver.md`, "Recoveries"): the getting rules play it as they play a deck search into
//! the hand, for In hand and every piece. The discard pile is public: no chance step. Each
//! board is small, with the prizes known (after a Poké Pad that found nothing), and the rules'
//! odds are checked against the reference search's.
//!
//! The cards, from their text: Night Stretcher (ASC-196): "Put a Pokémon or a Basic Energy
//! card from your discard pile into your hand."; Solrock (MEG-75) and Makuhita (MEG-72) are
//! Basics; Riolu (MEG-76), Basic; Mega Lucario ex (MEG-77) evolves from Riolu, Aura Jab {F};
//! Switch, an Item that switches your Active.

use super::can_attack::{best_line, can_attack, checked, no_way_of, outs_of};
use super::in_play_piece::{board, in_hand_of};
use super::inert::{SOLROCK, SWITCH};
use super::*;
use crate::cards::testing::in_hand as hand_ids;
use crate::cards::testing::with_in_discard;
use crate::solver::{OutKind, OutPlace, Place};

const NIGHT_STRETCHER: &str = "ASC-196";

/// `board` (Riolu Active with a Fighting Energy) with `hand` in the hand, then the first copy
/// of each of `discarded` moved from the hand to the discard pile.
fn with_discarded(
    hand: &[&'static str],
    discarded: &[&'static str],
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut with = discarded.to_vec();
    with.extend_from_slice(hand);
    let s = board(RIOLU, &with, deck);
    let ids: Vec<_> = discarded.iter().map(|p| hand_ids(&s, p)[0]).collect();
    with_in_discard(&s, &ids)
}

fn in_play(print: &str, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![print.into()],
        },
        at_least: 1,
        place,
    }
}

#[test]
fn in_hand_night_stretcher_takes_solrock_back() {
    let s = with_discarded(&[NIGHT_STRETCHER], &[SOLROCK], &[]);
    let (odds, answer) = checked(&s, &in_hand_of(SOLROCK, 1));
    assert_eq!(odds, 1.0);
    assert_eq!(no_way_of(&answer), None);
    assert_eq!(best_line(&s, &answer), ["Night Stretcher"]);
}

#[test]
fn in_play_night_stretcher_takes_a_basic_back_to_bench_it() {
    let s = with_discarded(&[NIGHT_STRETCHER], &[MAKUHITA], &[]);
    let (odds, answer) = checked(&s, &in_play(MAKUHITA, Place::Bench));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Night Stretcher", "bench Makuhita"]);
    // The recovery is the out, not the card it takes back.
    assert_eq!(
        outs_of(&answer),
        [(NIGHT_STRETCHER.into(), OutPlace::Hand, OutKind::Recovery)]
    );
}

#[test]
fn in_play_night_stretcher_takes_the_stage_1_back_to_evolve() {
    // Riolu has been in play since last turn: Mega Lucario ex from the discard pile evolves it.
    let s = with_discarded(&[NIGHT_STRETCHER], &[MEGA_LUCARIO_EX], &[]);
    let (odds, answer) = checked(&s, &can_attack(MEGA_LUCARIO_EX, "Aura Jab"));
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        ["Night Stretcher", "evolve into Mega Lucario ex"]
    );
}

#[test]
fn energy_night_stretcher_takes_a_basic_energy_back_to_attach() {
    // Riolu has one Fighting Energy; the second is in the discard pile.
    let s = with_discarded(&[NIGHT_STRETCHER], &[FIGHTING], &[]);
    let goal = Goal::EnergyAttached {
        pokemon: name(RIOLU),
        energy: Some("Fighting".into()),
        at_least: 2,
    };
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        ["Night Stretcher", "attach Basic Fighting Energy"]
    );
}

#[test]
fn with_nothing_the_filter_finds_in_the_discard_pile_it_isnt_proposed() {
    // Only a Switch in the discard pile: Night Stretcher finds nothing (the engine refuses it),
    // and the one Solrock is in the deck with no search for it.
    let s = with_discarded(&[NIGHT_STRETCHER], &[SWITCH], &[(SOLROCK, 1)]);
    let (_, answer) = checked(&s, &in_hand_of(SOLROCK, 1));
    assert!(!best_line(&s, &answer).contains(&"Night Stretcher".to_string()));
    // A Makuhita it could take, but no Solrock: not played for Solrock either.
    let s = with_discarded(&[NIGHT_STRETCHER], &[MAKUHITA], &[(SOLROCK, 1)]);
    let (_, answer) = checked(&s, &in_hand_of(SOLROCK, 1));
    assert!(!best_line(&s, &answer).contains(&"Night Stretcher".to_string()));
}
