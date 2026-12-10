//! A search before a shuffle that takes nothing a way needs is a thinning search (ticket M6b
//! 49, `docs/solver.md`, rule 3 and "The thinning option"): below "All thinning", a search
//! before a shuffle-and-draw Supporter is played first only when it takes a card a way needs,
//! else kept; a no-cost search that takes nothing stays a harmless play at "No thinning
//! searches". Expected odds are closed forms from the card text, and at "All thinning" the
//! reference search's.
//!
//! The cards, from their text: Poké Pad (POR-81) searches the deck for up to 1 Pokémon that
//! doesn't have a Rule Box; Mega Lucario ex (MEG-77) has a Rule Box; Riolu (MEG-76), Makuhita
//! (MEG-72) and Solrock (MEG-75) are Basics with no Ability; the test-only Draw 4 Supporter:
//! "Shuffle your hand into your deck. Then, draw 4 cards."

use super::can_attack::best_line;
use super::draw_before_shuffle::{answer_at, reference};
use super::inert::{PSYCHIC, SOLROCK, contents, play_first};
use super::*;
use crate::engine::Session;
use crate::solver::{GoalAnswer, Thinning};

/// Going second, after a Poké Pad that found nothing (the prizes 6 Psychic Energy): Solrock
/// Active, a second Poké Pad, the Draw 4 Supporter and 4 Psychic Energy in hand (the turn's
/// Energy not attached). The deck: 2 Riolu, Makuhita and Mega Lucario ex.
fn pad_and_draw_4() -> Session<'static> {
    let deck = contents(&[
        (SOLROCK, 1),
        (POKE_PAD, 2),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 2),
        (MAKUHITA, 1),
        (MEGA_LUCARIO_EX, 1),
        (PSYCHIC, 10),
    ]);
    let hand = [
        SOLROCK,
        POKE_PAD,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 4);
    s
}

fn riolu_and_lucario() -> Goal {
    Goal::And {
        parts: vec![in_hand(RIOLU, 1), in_hand(MEGA_LUCARIO_EX, 1)],
    }
}

fn odds_of(answer: &GoalAnswer) -> f64 {
    match answer {
        GoalAnswer::Odds { odds, .. } => *odds,
        _ => panic!("already true"),
    }
}

/// Whether any draw group of the answer keeps a thinnable card apart (#81).
fn keeps_a_thinnable_apart(answer: &GoalAnswer) -> bool {
    let GoalAnswer::Odds { solver, .. } = answer else {
        panic!("already true");
    };
    solver
        .draws
        .iter()
        .flat_map(|d| &d.groups)
        .flat_map(|g| &g.cards)
        .any(|c| c.thinnable)
}

/// C(n, k) as a float.
fn c(n: u32, k: u32) -> f64 {
    choose(n, k)
}

/// Draw 4 from `deck` cards with Mega Lucario ex and 2 Riolu among them, and `pad` Poké Pads
/// (each finds a Riolu after the draw): the chance of Mega Lucario ex and a Riolu or a Pad.
fn lucario_and_riolu(deck: u32, pad: u32) -> f64 {
    // Mega Lucario ex drawn, and the other 3 not all from the cards that are no Riolu or Pad.
    (c(deck - 1, 3) - c(deck - 1 - 2 - pad, 3)) / c(deck, 4)
}

#[test]
fn below_all_thinning_a_search_that_would_take_only_a_card_no_way_needs_is_kept() {
    // "Riolu and Mega Lucario ex in hand": Poké Pad finds Riolu (toward the goal) but nothing
    // finds Mega Lucario ex, so Draw 4 must. Played first, Poké Pad's take goes back into the
    // deck with the hand, so it takes Makuhita and benches it: the deck is 2 cards smaller, one
    // out fewer. That only makes the Supporter's draw better, a thin, proposed at "All
    // thinning" only.
    // - All: the Energy attached, Pad played for Makuhita: 4 of 6 (2 Riolu, Lucario, 3 Psychic).
    // - No thinning searches: the Energy attached, Pad kept: 4 of 8, the Pad an out.
    // - No thinning: Pad kept, nothing attached: 4 of 9.
    let s = pad_and_draw_4();
    let goal = riolu_and_lucario();
    let all = answer_at(&s, &goal, Thinning::All);
    let searches = answer_at(&s, &goal, Thinning::NoSearches);
    let none = answer_at(&s, &goal, Thinning::None);
    let expected = [
        lucario_and_riolu(6, 0),
        lucario_and_riolu(8, 1),
        lucario_and_riolu(9, 1),
    ];
    let got = [odds_of(&all), odds_of(&searches), odds_of(&none)];
    eprintln!("{got:?} vs {expected:?}");
    for (g, e) in got.iter().zip(expected) {
        assert!(close(*g, e), "{got:?} vs {expected:?}");
    }
    assert!(close(got[0], reference(&s, &goal)));
    assert!(got[1] <= got[0] + 1e-12 && got[2] <= got[1] + 1e-12);
    // Played for Makuhita at "All thinning" only.
    let all_line = best_line(&s, &all);
    assert!(all_line.contains(&"(Makuhita)".to_string()), "{all_line:?}");
    for answer in [&searches, &none] {
        let line = best_line(&s, answer);
        assert!(!line.contains(&"Poké Pad".to_string()), "{line:?}");
        assert!(!keeps_a_thinnable_apart(answer));
    }
}

#[test]
fn a_search_that_takes_a_card_a_way_needs_is_played_first_at_every_level() {
    // "Riolu in hand": Poké Pad takes Riolu, the goal reached, at every level.
    let s = pad_and_draw_4();
    let goal = in_hand(RIOLU, 1);
    for thinning in [Thinning::All, Thinning::NoSearches, Thinning::None] {
        let answer = answer_at(&s, &goal, thinning);
        assert_eq!(odds_of(&answer), 1.0, "{thinning:?}");
        assert_eq!(best_line(&s, &answer), ["Poké Pad", "(Riolu)"], "{thinning:?}");
    }
}

#[test]
fn a_search_that_takes_nothing_is_still_a_harmless_play_at_no_thinning_searches() {
    // "Mega Lucario ex in hand": Poké Pad finds nothing a way needs (Riolu and Makuhita), so it
    // is played before Draw 4 as a harmless play: it leaves the hand rather than going back.
    // - All: the Energy attached, the Pad takes Makuhita and benches it: 4 of 6.
    // - No thinning searches: the Energy attached, the Pad takes nothing (no option): 4 of 7.
    // - No thinning: no harmless play, the Pad kept: 4 of 9.
    let s = pad_and_draw_4();
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    let all = answer_at(&s, &goal, Thinning::All);
    let searches = answer_at(&s, &goal, Thinning::NoSearches);
    let none = answer_at(&s, &goal, Thinning::None);
    let got = [odds_of(&all), odds_of(&searches), odds_of(&none)];
    let expected = [4.0 / 6.0, 4.0 / 7.0, 4.0 / 9.0];
    eprintln!("{got:?} vs {expected:?}");
    for (g, e) in got.iter().zip(expected) {
        assert!(close(*g, e), "{got:?} vs {expected:?}");
    }
    assert!(close(got[0], reference(&s, &goal)));
    let line = best_line(&s, &searches);
    assert_eq!(
        line[..3],
        ["attach Basic Psychic Energy", "Poké Pad", "()"],
        "{line:?}"
    );
    assert!(!keeps_a_thinnable_apart(&searches));
    let line = best_line(&s, &none);
    assert!(!line.contains(&"Poké Pad".to_string()), "{line:?}");
}
