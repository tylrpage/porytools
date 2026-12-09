//! One discard choice for every cost that discards by count (ticket M6b 20, `docs/solver.md`,
//! "One model", "Discards by count"): cards no way reads, copies past what the ways can use,
//! cards only another alternative needs, then one needed card with a way back this turn (the
//! one with the most ways back). With none of these the play isn't proposed. Each board is
//! small, with the prizes known (after a Poké Pad that found nothing), and the rules' odds are
//! checked against the reference search's.
//!
//! The cards, from their text: Ultra Ball: "You can use this card only if you discard 2 other
//! cards from your hand. Search your deck for a Pokémon"; Hilda: "Search your deck for an
//! Evolution Pokémon and an Energy card"; Riolu (MEG-76) a Basic, Retreat Cost 2; Mega Lucario
//! ex (MEG-77) evolves from Riolu, Mega Brave {F}{F}; Switch switches your Active with 1 of
//! your Benched Pokémon. Only Ultra Ball finds Riolu; Hilda finds Mega Lucario ex and the
//! Basic Fighting Energy, so a Fighting Energy discarded to Ultra Ball has a way back while
//! another is in the deck.

use super::can_attack::{add, attach, best_line, can_attack, checked, decklist};
use super::inert::{SWITCH, play_first};
use super::*;
use crate::cards::testing::in_hand as hand_ids;
use crate::engine::Session;
use crate::solver::{GoalAnswer, LineStep};

const HILDA: &str = "WHT-84";

/// Going second, at your first turn's commands after a Poké Pad that found nothing (the prizes
/// 6 Hariyama): Riolu Active, `bench` on the Bench, the opening's other cards and the card
/// drawn (`rest`, 6 less the Bench) in hand. The deck also holds `deck`.
fn turn_1(bench: &[&'static str], rest: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut opening = vec![RIOLU];
    opening.extend_from_slice(bench);
    opening.push(POKE_PAD);
    opening.extend_from_slice(rest);
    let drawn = opening.pop().unwrap();
    assert_eq!(opening.len(), 7, "{opening:?}");
    // Hariyama fills the decklist.
    let mut list = deck.to_vec();
    let mut held = opening.clone();
    held.push(drawn);
    held.retain(|&p| p != HARIYAMA);
    add(&mut list, &held);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench.len(), &[HARIYAMA; 6], drawn);
    play_first(&mut s, POKE_PAD);
    s
}

fn all_in_hand(prints: &[&str]) -> Goal {
    Goal::And {
        parts: prints.iter().map(|p| in_hand(p, 1)).collect(),
    }
}

#[test]
fn a_spare_switch_goes_before_a_needed_energy_with_a_way_back() {
    // Riolu, Mega Lucario ex, a Fighting Energy and a Switch in hand. Ultra Ball (the only way
    // to Riolu) discards the second Switch, a copy past what the goal can use, and then the
    // Fighting Energy, whose copy Hilda finds beside Mega Lucario ex.
    let goal = all_in_hand(&[RIOLU, MEGA_LUCARIO_EX, FIGHTING, SWITCH]);
    let s = turn_1(
        &[MAKUHITA],
        &[ULTRA_BALL, HILDA, SWITCH, FIGHTING, SWITCH],
        &[(RIOLU, 1), (MEGA_LUCARIO_EX, 1), (FIGHTING, 1)],
    );
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(
        line[..2],
        ["Ultra Ball", "(Switch, Basic Fighting Energy)"],
        "{line:?}"
    );
    // With no other Fighting Energy in the deck there's no way back: nothing reaches.
    let s = turn_1(
        &[MAKUHITA],
        &[ULTRA_BALL, HILDA, SWITCH, FIGHTING, SWITCH],
        &[(RIOLU, 1), (MEGA_LUCARIO_EX, 1)],
    );
    let (odds, _) = checked(&s, &goal);
    assert_eq!(odds, 0.0);
}

#[test]
fn ultra_ball_takes_the_needed_energy_while_hilda_can_find_another() {
    // Can attack Mega Lucario ex and Riolu in hand: Riolu on the Bench (a Fighting Energy
    // attached last turn) evolves into Mega Lucario ex from Hilda; the Energy in hand makes
    // Mega Brave; Switch brings it Active (Riolu Active has nothing for its Retreat Cost 2).
    // Ultra Ball, for the Riolu to hold, has only Hariyama spare: it takes the Fighting
    // Energy too, and Hilda finds the deck's other one with Mega Lucario ex.
    let goal = Goal::And {
        parts: vec![can_attack(MEGA_LUCARIO_EX, "Mega Brave"), in_hand(RIOLU, 1)],
    };
    let board = |energy_in_deck: u32| {
        let mut s = turn_1(
            &[RIOLU],
            &[FIGHTING, ULTRA_BALL, HILDA, SWITCH, HARIYAMA],
            &[(RIOLU, 1), (MEGA_LUCARIO_EX, 1), (FIGHTING, 1 + energy_in_deck)],
        );
        let riolu = s.state().players[0].bench[0].stack[0];
        attach(&mut s, FIGHTING, riolu);
        next_turn(&mut s, FIGHTING);
        s
    };
    let s = board(1);
    assert_eq!(hand_ids(&s, FIGHTING).len(), 1);
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(
        line[..2],
        ["Ultra Ball", "(Hariyama, Basic Fighting Energy)"],
        "{line:?}"
    );
    // No other Fighting Energy in the deck: no way back, so Ultra Ball isn't played.
    let (odds, answer) = checked(&board(0), &goal);
    assert_eq!(odds, 0.0);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    assert!(
        !matches!(&tree.root, LineStep::Command { command: crate::engine::Command::PlayCard { card }, .. }
            if board(0).card(*card).is_some_and(|c| c.name == "Ultra Ball")),
        "{:?}",
        tree.root
    );
}
