//! In play goals on the one loop (ticket M6b 16, `docs/solver.md`, "One model: goal parts
//! declare pieces", "Board plays before a shuffle"): the In play and Active pieces' board rules
//! (bench, evolve, switch) in the loop, their cards found by the getting rules, and before a
//! shuffle a play toward a piece made first. Where a limit is contested (the last Bench spot,
//! wanted by two alternatives), each use is valued. Each board is small, with the prizes known
//! (after a Poké Pad that found nothing), and the rules' odds are checked against the
//! reference search's (`checked`).
//!
//! The cards, from their text: Riolu (MEG-76), Makuhita (MEG-72), Solrock (MEG-75) and Dreepy
//! (ASC-158) are Basic; Mega Lucario ex (MEG-77) evolves from Riolu; Switch: switch your Active
//! Pokémon with 1 of your Benched Pokémon; the test-only Draw 4 Supporter: "Shuffle your hand
//! into your deck. Then, draw 4 cards." No Energy in these decklists: no retreat.

use super::can_attack::{add, best_line, checked, decklist};
use super::inert::{SOLROCK, SWITCH, play_first};
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, next_turn};
use crate::engine::Session;
use crate::solver::{GoalAnswer, LineStep, Place};

pub(super) const DREEPY: &str = "ASC-158";

pub(super) fn in_play(print: &str, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![print.into()],
        },
        at_least: 1,
        place,
    }
}

fn c(n: u32, k: u32) -> f64 {
    choose(n, k)
}

/// Going second, the prizes 6 Hariyama: Solrock Active (no Energy in the decklist: it can't
/// retreat) and `bench` on the Bench; on your second turn, after a Poké Pad that found nothing,
/// in hand the Draw 4 Supporter, Hariyama and `hand`. The deck also holds `deck`.
pub(super) fn board(
    bench: &[&'static str],
    hand: &[&'static str],
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut opening = vec![SOLROCK];
    opening.extend_from_slice(bench);
    opening.push(POKE_PAD);
    opening.extend_from_slice(hand);
    assert!(opening.len() <= 7, "{opening:?}");
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut list = deck.to_vec();
    add(&mut list, &opening);
    add(&mut list, &[DRAW_4_SUPPORTER]);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench.len(), &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, DRAW_4_SUPPORTER);
    play_first(&mut s, POKE_PAD);
    s
}

/// The cards the Supporter's draw comes from once `played` cards of the hand are played (the
/// Supporter among them): the deck and the rest of the hand.
pub(super) fn pool(s: &Session, played: u32) -> u32 {
    let me = &s.state().players[0];
    me.deck.size() + me.hand.len() as u32 - played
}

/// The words of the root's options, or of its one line.
fn root_plays(s: &Session<'static>, answer: &GoalAnswer) -> Vec<String> {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    match &tree.root {
        LineStep::Options { options, .. } => options
            .iter()
            .map(|o| format!("{:?} {}", o.play, o.print))
            .collect(),
        _ => best_line(s, answer),
    }
}

#[test]
fn a_basic_x_is_benched_before_the_supporter_then_its_draw_looks_for_switch() {
    // Riolu Active: Riolu benched first (a play toward the piece is never held back through
    // the shuffle), then the Draw 4 Supporter draws 4 of the deck and Hariyama for Switch.
    for switches in [1, 2] {
        let s = board(&[], &[RIOLU], &[(SWITCH, switches)]);
        let n = pool(&s, 2);
        let expected = 1.0 - c(n - switches, 4) / c(n, 4);
        let (odds, answer) = checked(&s, &in_play(RIOLU, Place::Active));
        assert!(close(odds, expected), "{switches} Switch: {odds} vs {expected}");
        let line = best_line(&s, &answer);
        assert_eq!(line[0], "bench Riolu", "{line:?}");
        assert_eq!(line[1], "Draw 4 Supporter", "{line:?}");
    }
}

#[test]
fn an_evolution_is_made_before_the_supporter() {
    // Riolu on the Bench since last turn, Mega Lucario ex in hand: evolved first, then the
    // Supporter's draw looks for Switch.
    let s = board(&[RIOLU], &[MEGA_LUCARIO_EX], &[(SWITCH, 1)]);
    let n = pool(&s, 2);
    let expected = 1.0 - c(n - 1, 4) / c(n, 4);
    let (odds, answer) = checked(&s, &in_play(MEGA_LUCARIO_EX, Place::Active));
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert_eq!(best_line(&s, &answer)[0], "evolve into Mega Lucario ex");
    // In play anywhere: the evolution alone reaches it.
    let (odds, answer) = checked(&s, &in_play(MEGA_LUCARIO_EX, Place::InPlay));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["evolve into Mega Lucario ex"]);
}

#[test]
fn the_last_bench_spot_contested_before_the_supporter_both_uses_valued() {
    // One spot left on the Bench (four Dreepy), Riolu in hand, Makuhita in the deck: "Riolu
    // Active or Makuhita in play". Riolu benched takes the spot, and the Draw 4 Supporter
    // looks for Switch; kept, Riolu goes back with the hand and the draw looks for Makuhita
    // (or Riolu and Switch). Both are valued: the better one is the answer.
    let goal = Goal::Or {
        parts: vec![in_play(RIOLU, Place::Active), in_play(MAKUHITA, Place::InPlay)],
    };
    for (switches, benched_first) in [(1, false), (3, true)] {
        let s = board(&[DREEPY; 4], &[RIOLU], &[(SWITCH, switches), (MAKUHITA, 1)]);
        // Benched: the deck and Hariyama, Switch among them.
        let n = pool(&s, 2);
        let bench = 1.0 - c(n - switches, 4) / c(n, 4);
        // Kept: the deck, Hariyama and Riolu; Makuhita, or Riolu and Switch.
        let n = pool(&s, 1);
        let no_makuhita = c(n - 1, 4);
        let no_makuhita_riolu_and_switch =
            c(n - 1, 4) - c(n - 2, 4) - c(n - 1 - switches, 4) + c(n - 2 - switches, 4);
        let keep = 1.0 - (no_makuhita - no_makuhita_riolu_and_switch) / c(n, 4);
        assert_eq!(bench > keep, benched_first, "{bench} vs {keep}");
        let (odds, answer) = checked(&s, &goal);
        assert!(
            close(odds, bench.max(keep)),
            "{odds} vs {bench} benched, {keep} kept"
        );
        let line = root_plays(&s, &answer);
        let first = if benched_first {
            "bench Riolu"
        } else {
            "Draw 4 Supporter"
        };
        assert_eq!(line[0], first, "{line:?}");
    }
}
