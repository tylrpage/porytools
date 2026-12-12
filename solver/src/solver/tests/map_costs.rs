//! Costs and refusals come from the engine (ticket M6c 05, `docs/solver.md`, "The map of
//! ways"; ADR 0009, pillar 3): the goal "X is Active" on small boards with no draw, where what
//! the retreat costs, or whether it is allowed at all, is changed by another card. Nothing in
//! the map reads what a card raises or lowers: a card not in play yet is judged by the engine
//! on a copy of the position with the card put into play, and a play the engine refuses drops
//! its line. Each board is checked three ways (`map_active::checked`): never above the
//! reference search, never below the site's solver at any thinning level, and the dump naming
//! each way of the line.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic. Air Balloon (ASC-181): "The Retreat Cost of the Pokémon this card is attached to is
//! {C}{C} less." Light Test Stadium (TEST-37): each Pokémon in play's Retreat Cost is {C}
//! less. Heavy Test Tool (TEST-38): the Retreat Cost of the Pokémon it is attached to is {C}
//! more. Clinging Test Pokémon (TEST-27), Clinging Bite: "During your opponent's next turn,
//! the Defending Pokémon can't retreat." Switch: "Switch your Active Pokémon with 1 of your
//! Benched Pokémon." The rulebook: once a turn an Energy card from the hand may be attached to
//! one of your Pokémon, and the Active may retreat by discarding Energy for its Retreat Cost;
//! a Pokémon Tool is attached from the hand to one of your Pokémon; one Stadium a turn.

use super::can_attack::{active, attach, benched, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked, played, ways};
use super::*;
use crate::engine::{Command, Outcome, Pause, Pick, Session};
use crate::solver::Place;

const AIR_BALLOON: &str = "ASC-181";
const LIGHT_STADIUM: &str = "TEST-37";
const HEAVY_TOOL: &str = "TEST-38";
const CLINGING: &str = "TEST-27";

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn riolu_is_active(s: &Session) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(RIOLU)
}

/// Going second, Makuhita Active and Riolu Benched, at your turn 2 with Makuhita holding a
/// Fighting Energy from turn 1. `hand` is in the hand too (with Hariyama), and in the deck.
/// With `attachment_used`, this turn's attachment is spent on Riolu, so Makuhita is one
/// Energy short of its Retreat Cost with no Energy to come; else a Fighting Energy is in the
/// hand.
fn board(hand: &[&'static str], attachment_used: bool) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = vec![(MAKUHITA, 1), (RIOLU, 1), (FIGHTING, 2)];
    for &p in hand {
        match list.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
    let mut opening = vec![MAKUHITA, RIOLU, FIGHTING, FIGHTING];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let makuhita = active(&s);
    attach(&mut s, FIGHTING, makuhita);
    next_turn(&mut s, HARIYAMA);
    if attachment_used {
        let riolu = benched(&s, 0);
        attach(&mut s, FIGHTING, riolu);
    }
    s
}

/// Plays the Tool in the hand onto your Active.
fn tool_onto_active(s: &mut Session, print: &str) {
    let card = crate::cards::testing::in_hand(s, print)[0];
    let onto = active(s);
    s.submit(Command::PlayCard { card }).unwrap();
    if let Pause::Choice(_) = s.pause() {
        s.answer(&[Pick::Card(onto)]).unwrap();
    }
    assert_eq!(s.pause(), &Pause::Commands(0));
}

#[test]
fn air_balloon_in_the_hand_pays_the_retreat_one_energy_short() {
    let s = board(&[AIR_BALLOON], true);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Air Balloon", "retreat"]);
    let after = played(&s, &answer);
    assert!(riolu_is_active(&after));
    // The Balloon went onto the Active: the engine found the cost paid with it there, and
    // not with it on Riolu.
    assert!(
        answer
            .dump
            .contains("attach a Tool → p2 [puts a card onto a Benched Pokémon]"),
        "{}",
        answer.dump
    );
}

#[test]
fn a_stadium_that_lowers_the_retreat_cost_in_the_hand_pays_the_retreat_one_energy_short() {
    let s = board(&[LIGHT_STADIUM], true);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Light Test Stadium", "retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn with_no_card_that_lowers_the_cost_the_retreat_one_energy_short_is_dead() {
    // The twin of both: Switch-less, nothing to put into play.
    let s = board(&[], true);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
}

#[test]
fn a_tool_raising_the_cost_past_what_can_be_paid_leaves_switch_as_the_line() {
    // Makuhita with the Heavy Test Tool: Retreat Cost 3, one Energy attached and one to
    // attach. The retreat can't be paid; Switch is the line.
    let mut s = board(&[HEAVY_TOOL, SWITCH], false);
    tool_onto_active(&mut s, HEAVY_TOOL);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn a_tool_raising_the_cost_past_what_can_be_paid_with_no_switch_is_0_percent() {
    let mut s = board(&[HEAVY_TOOL], false);
    tool_onto_active(&mut s, HEAVY_TOOL);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    // The attachment is played and leaves the cost short; nothing else serves it.
    assert!(
        answer.dump.contains("by w0: no play: dropped: no line makes p2"),
        "{}",
        answer.dump
    );
}

#[test]
fn without_the_tool_the_same_board_retreats() {
    // The twin: the attachment pays the printed cost of 2.
    let s = board(&[HEAVY_TOOL], false);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["attach an Energy", "retreat"]);
}

/// You go first: Makuhita Active with a Fighting Energy, Riolu Benched, `hand` in the hand
/// with another Fighting Energy. The opponent's Clinging Test Pokémon used Clinging Bite on
/// Makuhita: at your turn 2 it can't retreat.
fn clung(hand: &[&'static str]) -> Session<'static> {
    let mut yours = vec![MAKUHITA, RIOLU, FIGHTING, FIGHTING];
    yours.extend_from_slice(hand);
    let mut s = facing(&yours, 1, &[CLINGING], 0);
    let makuhita = active(&s);
    attach(&mut s, FIGHTING, makuhita);
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(1));
    s.submit(Command::Attack { attack: 0 }).unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

#[test]
fn an_effect_that_stops_the_retreat_drops_it_and_switch_is_the_line() {
    let s = clung(&[SWITCH]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(
        answer.dump.contains("refused by the engine: RetreatLockedOut"),
        "{}",
        answer.dump
    );
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn an_effect_that_stops_the_retreat_with_no_switch_is_0_percent() {
    let s = clung(&[]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer.dump.contains("refused by the engine: RetreatLockedOut"),
        "{}",
        answer.dump
    );
}
