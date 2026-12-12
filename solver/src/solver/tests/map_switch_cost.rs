//! A switch is a way to "the Retreat Cost paid" (ticket M6c 15, `docs/solver.md`, "The map of
//! ways"; ADR 0009, pillar 3): the piece reads whatever Pokémon is Active, so any move of a
//! Benched Pokémon to the Active Spot may make it true, judged by the engine on a copy of the
//! position with the switch done. Each board is checked three ways (`map_active::checked`):
//! never above the reference search, never below the site's solver at any thinning level, and
//! the dump naming each way of the line.
//!
//! The cards, from their text: Snover (MEG-35), Basic Water, Retreat Cost 3; Marill (SCR-33),
//! Basic Water, Retreat Cost 1; Wailmer (JTG-40), Basic Water, Retreat Cost 3; Riolu (MEG-76),
//! Basic Fighting. Surfing Beach (MEG-129): "Once during each player's turn, that player may
//! switch their Active Water Pokémon with 1 of their Benched Water Pokémon." Switch: "Switch
//! your Active Pokémon with 1 of your Benched Pokémon." The rulebook: the Active may retreat
//! once a turn by discarding Energy for its Retreat Cost; an Energy card from the hand may be
//! attached once a turn; one Stadium a turn; switching by an effect isn't the retreat.

use super::can_attack::{attach, benched, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked, played, ways};
use super::*;
use crate::engine::{Command, Session};
use crate::solver::Place;

const SURFING_BEACH: &str = "MEG-129";
const SNOVER: &str = "MEG-35";
const MARILL: &str = "SCR-33";
const WAILMER: &str = "JTG-40";
const WATER: &str = "MEE-3";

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

/// Going second, at your turn 1: Snover Active with no Energy (3 short of its Retreat Cost),
/// `water` and Riolu on the Bench, this turn's attachment spent: a Water Energy onto `water`
/// when `water_pays`, else onto Riolu. `hand` is in the hand too (with Hariyama); with
/// `stadium_played`, Surfing Beach is played from the hand first (the turn's Stadium play).
fn board(
    water: &'static str,
    water_pays: bool,
    hand: &[&'static str],
    stadium_played: bool,
) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = vec![(SNOVER, 1), (water, 1), (RIOLU, 1), (WATER, 1)];
    for &p in hand {
        list.push((p, 1));
    }
    let mut opening = vec![SNOVER, water, RIOLU, WATER];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 2, &[HARIYAMA; 6], HARIYAMA);
    let onto = if water_pays {
        benched(&s, 0)
    } else {
        benched(&s, 1)
    };
    attach(&mut s, WATER, onto);
    if stadium_played {
        let card = crate::cards::testing::in_hand(&s, SURFING_BEACH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }
    s
}

#[test]
fn surfing_beach_in_the_hand_brings_up_a_water_pokemon_that_can_retreat_into_riolu() {
    let s = board(MARILL, true, &[SURFING_BEACH], false);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Surfing Beach", "use Surfing Beach", "retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn surfing_beach_in_play_brings_up_a_water_pokemon_that_can_retreat_into_riolu() {
    let s = board(MARILL, true, &[SURFING_BEACH], true);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["use Surfing Beach", "retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn when_the_benched_water_pokemon_cant_pay_its_own_cost_either_surfing_beach_is_no_nearer() {
    // Wailmer is 3 Energy short, as Snover is: the switch brings the piece no nearer.
    let s = board(WAILMER, false, &[SURFING_BEACH], true);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.line, []);
    let surfing = answer
        .dump
        .lines()
        .find(|l| l.contains("use Surfing Beach → p2 "))
        .unwrap_or_else(|| panic!("{}", answer.dump));
    assert!(surfing.ends_with("p2 is no nearer)"), "{surfing}");
}

#[test]
fn with_switch_in_the_hand_switch_to_riolu_is_kept_over_a_switch_then_the_retreat() {
    let s = board(MARILL, true, &[SWITCH], false);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(riolu_is_active(&played(&s, &answer)));
    // Switch to Marill is a way to the Retreat Cost paid too, but not the line.
    assert!(answer.dump.contains("Switch → p2 "), "{}", answer.dump);
}

/// The opponent's Surfing Beach, played on their turn 1 (going first), is the Stadium in play
/// at your turn 1, with Snover Active, Marill (a Water Energy attached) and Riolu Benched and
/// no Surfing Beach in your deck.
fn board_with_the_opponents_beach() -> Session<'static> {
    use crate::engine::{Opponent, Outcome, Pick};
    use crate::game::action::Coin;
    use crate::solver::tests::can_attack::decklist as filled;
    let you = filled(&[(SNOVER, 1), (MARILL, 1), (RIOLU, 1), (WATER, 1)]);
    let them = filled(&[(SURFING_BEACH, 1), (MAKUHITA, 1)]);
    let prints = |list: &[&str]| list.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let mut s = Session::new_game(crate::cards::testing::cards(), you, Opponent::Deck(them), 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(1)]).unwrap();
    s.call(Outcome::Cards(prints(&[
        SNOVER, MARILL, RIOLU, WATER, HARIYAMA, HARIYAMA, HARIYAMA,
    ])))
    .unwrap();
    s.call(Outcome::Cards(prints(&[
        MAKUHITA,
        SURFING_BEACH,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ])))
    .unwrap();
    for (player, bench) in [(0usize, 2usize), (1, 0)] {
        let dealt = s.state().players[player].hand.clone();
        s.submit(Command::PlaceStart {
            active: Some(dealt[0]),
            bench: dealt[1..=bench].to_vec(),
        })
        .unwrap();
    }
    s.call(Outcome::Cards(prints(&[HARIYAMA; 6]))).unwrap();
    s.call(Outcome::Cards(prints(&[HARIYAMA; 6]))).unwrap();
    s.call(Outcome::Cards(prints(&[HARIYAMA]))).unwrap();
    let beach = s.state().players[1]
        .hand
        .iter()
        .copied()
        .find(|&id| s.state().print_of(id) == Some(SURFING_BEACH))
        .unwrap();
    s.submit(Command::PlayCard { card: beach }).unwrap();
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(prints(&[HARIYAMA]))).unwrap();
    let marill = benched(&s, 0);
    attach(&mut s, WATER, marill);
    s
}

#[test]
fn the_opponents_surfing_beach_in_play_is_used_the_same_way() {
    let s = board_with_the_opponents_beach();
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["use Surfing Beach", "retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}
