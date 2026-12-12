//! A way's unmet piece has ways of its own (ticket M6c 04, `docs/solver.md`, "The map of
//! ways"): the goal "X is Active" on small boards with no draw, where the way to it needs a
//! piece that doesn't hold and the map follows that piece's own ways. One board for each kind
//! of way below, and for each a twin where the way is dead. Each board is checked three ways
//! (`map_active::checked`): never above the reference search, never below the site's solver
//! at any thinning level, and the dump naming each way of the line.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic; Hariyama (MEG-73), Stage 1, evolves from Makuhita, Retreat Cost 3; Pawniard
//! (PR-SV-111), Basic Darkness. Energy Switch: "Move a Basic Energy from 1 of your Pokémon to
//! another of your Pokémon." Latias ex's Skyliner: "Your Basic Pokémon in play have no Retreat
//! Cost." Pecharunt ex's Subjugating Chains: "Once during your turn, you may switch 1 of your
//! Benched Darkness Pokémon, except any Pecharunt ex, with your Active Pokémon. …" Switch:
//! "Switch your Active Pokémon with 1 of your Benched Pokémon." The rulebook: once a turn an
//! Energy card from the hand may be attached to one of your Pokémon, and the Active may
//! retreat by discarding Energy for its Retreat Cost; a Basic Pokémon may be put onto the
//! Bench (5 spots); a Pokémon can't evolve on the player's first turn or the turn it was put
//! into play.

use super::can_attack::{active, attach, benched, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked, played, ways};
use super::*;
use crate::engine::{Command, Session};
use crate::solver::Place;

const ENERGY_SWITCH: &str = "MEG-115";
const LATIAS_EX: &str = "SSP-76";
const PECHARUNT_EX: &str = "SFA-39";
const PAWNIARD: &str = "PR-SV-111";
const MIST: &str = "TEF-161"; // a Special Energy

/// Going second, at your first turn: `opening[0]` Active, the next `bench` Benched, the rest in
/// the hand with Hariyama. The deck holds the opening's cards and Hariyama.
fn opening(opening: &[&'static str], bench: usize) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = Vec::new();
    for &p in opening.iter().filter(|&&p| p != HARIYAMA) {
        match list.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
    let mut hand = opening.to_vec();
    while hand.len() < 7 {
        hand.push(HARIYAMA);
    }
    your_turn_1_going_second(decklist(&list), &hand, bench, &[HARIYAMA; 6], HARIYAMA)
}

fn active_is(s: &Session, print: &str) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(print)
}

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

/// Makuhita Active with a Fighting Energy from turn 1, Riolu Benched, at your turn 2 with a
/// Fighting Energy in the hand and `hand`.
fn one_energy_short(hand: &[&'static str]) -> Session<'static> {
    let mut cards = vec![MAKUHITA, RIOLU, FIGHTING, FIGHTING];
    cards.extend_from_slice(hand);
    let mut s = opening(&cards, 1);
    let pk = active(&s);
    attach(&mut s, FIGHTING, pk);
    next_turn(&mut s, HARIYAMA);
    s
}

#[test]
fn the_retreat_short_of_its_cost_is_paid_by_the_turns_attachment() {
    let s = one_energy_short(&[]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["attach an Energy", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn with_the_attachment_already_made_the_retreat_short_of_its_cost_is_dead() {
    let mut s = one_energy_short(&[]);
    let riolu = benched(&s, 0);
    attach(&mut s, FIGHTING, riolu);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.no_way.as_deref(), Some("Riolu in the Active Spot"));
    assert!(
        answer
            .dump
            .contains("the Energy attachment not used this turn: doesn't hold, never again this turn"),
        "{}",
        answer.dump
    );
}

/// Makuhita Active with a Fighting Energy, Riolu Benched with `on_riolu` attached this turn
/// (the attachment used), Energy Switch in the hand.
fn energy_switch_board(on_riolu: &'static str) -> Session<'static> {
    let mut s = one_energy_short(&[ENERGY_SWITCH, on_riolu]);
    let riolu = benched(&s, 0);
    attach(&mut s, on_riolu, riolu);
    s
}

#[test]
fn energy_switch_moves_a_basic_energy_onto_the_active_to_pay_the_retreat() {
    let s = energy_switch_board(FIGHTING);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Energy Switch", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn with_only_a_special_energy_on_the_bench_energy_switch_is_dead() {
    let s = energy_switch_board(MIST);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert!(answer.dump.contains("Energy Switch → p2"), "{}", answer.dump);
}

#[test]
fn the_attachment_and_energy_switch_together_pay_a_retreat_cost_of_two() {
    // Makuhita Active with no Energy, Riolu Benched with a Fighting Energy from turn 1, at turn
    // 2 with a Fighting Energy and Energy Switch in the hand.
    let mut s = opening(&[MAKUHITA, RIOLU, FIGHTING, FIGHTING, ENERGY_SWITCH], 1);
    let riolu = benched(&s, 0);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, HARIYAMA);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["attach an Energy", "Energy Switch", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn benching_latias_ex_makes_a_basic_actives_retreat_free() {
    let s = opening(&[MAKUHITA, RIOLU, LATIAS_EX], 1);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    // Benching Latias ex is a way to the Retreat Cost paid because the engine, on a copy of
    // the position with it on the Bench, finds Makuhita's cost paid: nothing is read from its
    // card file.
    assert_eq!(ways(&answer), ["bench", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn with_the_bench_full_latias_ex_cant_be_benched() {
    let s = opening(
        &[MAKUHITA, RIOLU, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, LATIAS_EX],
        5,
    );
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer.dump.contains("a Bench spot free: doesn't hold, no way"),
        "{}",
        answer.dump
    );
}

#[test]
fn latias_ex_does_nothing_for_an_evolved_active() {
    // Hariyama (Stage 1) Active, evolved from Makuhita at turn 2; Latias ex in the hand.
    let mut s = opening(&[MAKUHITA, RIOLU, LATIAS_EX, HARIYAMA], 1);
    next_turn(&mut s, HARIYAMA);
    let card = crate::cards::testing::in_hand(&s, HARIYAMA)[0];
    let onto = active(&s);
    s.submit(Command::Evolve { card, onto }).unwrap();
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    // The engine, on a copy with Latias ex benched, finds the cost no lower.
    assert!(
        answer
            .dump
            .contains("on a copy with the card put into play, p2 is no nearer"),
        "{}",
        answer.dump
    );
}

fn pawniard_active() -> Goal {
    in_play(PAWNIARD, Place::Active)
}

#[test]
fn subjugating_chains_switches_a_benched_darkness_pokemon_up() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, PAWNIARD], 2);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Pecharunt ex's Subjugating Chains"]);
    assert!(active_is(&played(&s, &answer), PAWNIARD));
}

#[test]
fn a_darkness_pokemon_in_the_hand_is_benched_then_switched_up_by_subjugating_chains() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, PAWNIARD], 1);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["bench", "Pecharunt ex's Subjugating Chains"]);
    assert!(active_is(&played(&s, &answer), PAWNIARD));
}

#[test]
fn pecharunt_ex_in_the_hand_is_benched_to_use_subjugating_chains() {
    let s = opening(&[MAKUHITA, PAWNIARD, PECHARUNT_EX], 1);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["bench", "Pecharunt ex's Subjugating Chains"]);
    assert!(active_is(&played(&s, &answer), PAWNIARD));
}

#[test]
fn subjugating_chains_is_no_way_for_a_pokemon_not_passing_its_filter() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, RIOLU], 2);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    // Riolu passing its filter on the Bench has no way. (The goal still has an unmet way on
    // the map: Makuhita evolved on the Bench, once moved there, is judged by the engine only
    // then, so no piece is named.)
    assert!(
        answer
            .dump
            .contains("Riolu passing [Pokemon, OfType(Darkness), NotNamed(\"Pecharunt ex\")] on the Bench: doesn't hold, no way"),
        "{}",
        answer.dump
    );
}

#[test]
fn subjugating_chains_is_never_a_way_for_pecharunt_ex_itself() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, PAWNIARD], 2);
    let answer = checked(&s, &in_play(PECHARUNT_EX, Place::Active));
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer
            .dump
            .contains("Pecharunt ex passing [Pokemon, OfType(Darkness), NotNamed(\"Pecharunt ex\")] on the Bench: doesn't hold, no way"),
        "{}",
        answer.dump
    );
}

fn hariyama_active() -> Goal {
    in_play(HARIYAMA, Place::Active)
}

#[test]
fn x_evolved_on_the_bench_then_moved_up_when_the_goal_names_the_evolved_pokemon() {
    // Riolu Active, Makuhita Benched since turn 1, at turn 2 with Hariyama and Switch.
    let mut s = opening(&[RIOLU, MAKUHITA, SWITCH, HARIYAMA], 1);
    next_turn(&mut s, HARIYAMA);
    let answer = checked(&s, &hariyama_active());
    assert_eq!(answer.floor, 1.0);
    let mut line = ways(&answer);
    line.sort();
    assert_eq!(line, ["Switch", "evolve"]);
    // Both orders are lines: evolve on the Bench then Switch, and Switch Makuhita up then
    // evolve it in the Active Spot (Makuhita Active is reached by two paths down the map).
    assert!(
        answer.dump.contains("evolve, Switch: makes it"),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains("Switch, evolve: makes it"),
        "{}",
        answer.dump
    );
    assert!(active_is(&played(&s, &answer), HARIYAMA));
}

#[test]
fn a_pokemon_put_on_the_bench_this_turn_cant_evolve_to_be_moved_up() {
    // As above, but Makuhita is benched from the hand this turn.
    let mut s = opening(&[RIOLU, SWITCH, MAKUHITA, HARIYAMA], 0);
    next_turn(&mut s, HARIYAMA);
    let card = crate::cards::testing::in_hand(&s, MAKUHITA)[0];
    s.submit(Command::PlayBasic { card }).unwrap();
    let answer = checked(&s, &hariyama_active());
    assert_eq!(answer.floor, 0.0);
    assert!(answer.dump.contains("refused by the engine"), "{}", answer.dump);
}
