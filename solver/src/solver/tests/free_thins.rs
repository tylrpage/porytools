//! One thin before a shuffle from the ways left (ticket M6b 51, `docs/solver.md`, rule 3,
//! "Board plays before a shuffle"): a play of a card from the hand before a shuffle-and-draw
//! Supporter is a **free thin** when no way left loses anything by it, the same rule for a goal
//! in the hand and a goal with pieces on the board. Expected odds are closed forms from the card
//! text, and each equals the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76) and Makuhita (MEG-72) are Basics with no Ability;
//! Mega Lucario ex (MEG-77) evolves from Riolu; Solrock (MEG-75) is a Basic used as blank;
//! Hariyama (MEG-73) evolves from Makuhita. Poké Pad: search your deck for a Pokémon that
//! doesn't have a Rule Box. The test-only Draw 4 Supporter: "Shuffle your hand into your deck.
//! Then, draw 4 cards."; Makuhita Draw Pokémon: "Once during your turn, if you have Makuhita in
//! play, you may draw 2 cards." The Bench holds 5 Pokémon.

use super::can_attack::best_line;
use super::draw_before_shuffle::{answer_at, reference};
use super::draws_on_pieces::{c, deck_size};
use super::in_play_counts::{board, checked, count};
use super::inert::SOLROCK;
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, MAKUHITA_DRAW_POKEMON};
use crate::engine::Session;
use crate::solver::{GoalAnswer, Place, Thinning};

fn odds_of(answer: &GoalAnswer) -> f64 {
    match answer {
        GoalAnswer::Odds { odds, .. } => *odds,
        _ => panic!("already true"),
    }
}

/// The cards the Draw 4 Supporter draws from: the deck and the hand but the Supporter and the
/// `thinned` cards played before it.
fn drawn_from(s: &Session, thinned: u32) -> u32 {
    deck_size(s) + s.state().players[0].hand.len() as u32 - 1 - thinned
}

/// The chance 4 cards from `n` hold at least `k` of `outs`.
fn at_least(n: u32, outs: u32, k: u32) -> f64 {
    (k..=outs.min(4))
        .map(|i| c(outs, i) * c(n - outs, 4 - i))
        .sum::<f64>()
        / c(n, 4)
}

/// Riolu Active since your first turn, the Draw 4 Supporter, Makuhita and a Basic Fighting
/// Energy in hand (then Hariyama), Mega Lucario ex in the deck.
fn riolu_and_makuhita() -> Session<'static> {
    board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, MAKUHITA, FIGHTING],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1)],
    )
}

#[test]
fn a_free_basic_is_benched_on_a_goal_with_pieces_on_the_board() {
    // "Mega Lucario ex in play": its way is Riolu, in play, evolving; nothing reads Makuhita, the
    // Bench or the attachment. Makuhita benched and the Energy attached, both free thins: Draw 4
    // from the deck and the Hariyama left, 2 cards fewer.
    let s = riolu_and_makuhita();
    let goal = count(&[MEGA_LUCARIO_EX], 1, Place::InPlay);
    let (odds, answer) = checked(&s, &goal, "Mega Lucario ex in play, Makuhita in hand");
    let expected = at_least(drawn_from(&s, 2), 1, 1);
    assert!(close(odds, expected), "{odds} vs {expected}");
    let line = best_line(&s, &answer);
    for play in ["bench Makuhita", "attach Basic Fighting Energy"] {
        assert!(line.contains(&play.to_string()), "{line:?}");
    }
    // The same at "No thinning searches" (a Bench or an attachment isn't a search); none at
    // "No thinning".
    let searches = answer_at(&s, &goal, Thinning::NoSearches);
    assert!(close(odds_of(&searches), expected));
    let none = answer_at(&s, &goal, Thinning::None);
    let unthinned = at_least(drawn_from(&s, 0), 1, 1);
    assert!(
        close(odds_of(&none), unthinned),
        "{} vs {unthinned}",
        odds_of(&none)
    );
    assert_eq!(best_line(&s, &none)[..2], ["Draw 4 Supporter", "draw"]);
}

#[test]
fn a_bench_spot_a_way_after_the_draw_could_use_is_kept() {
    // Solrock Active, 3 Solrock benched: 2 spots. "2 Riolu in play" with none in play wants both
    // spots after the draw, so Makuhita stays in the hand and goes back with it. "Riolu in play"
    // wants one: Makuhita takes the other, a free thin.
    let s = board(
        SOLROCK,
        &[SOLROCK, SOLROCK, SOLROCK],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 3)],
    );
    let two = count(&[RIOLU], 2, Place::InPlay);
    let (odds, answer) = checked(&s, &two, "2 Riolu in play, 2 spots");
    let expected = at_least(drawn_from(&s, 0), 3, 2);
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert!(!best_line(&s, &answer).contains(&"bench Makuhita".to_string()));
    let one = count(&[RIOLU], 1, Place::InPlay);
    let (odds, answer) = checked(&s, &one, "Riolu in play, 2 spots");
    let expected = at_least(drawn_from(&s, 1), 3, 1);
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert_eq!(best_line(&s, &answer)[0], "bench Makuhita");
}

#[test]
fn a_basic_an_out_requires_is_not_thinned() {
    // Makuhita Draw Pokémon Active: its Ability, an out, requires Makuhita in play, so Makuhita
    // is no thin and goes back with the hand: Draw 4 from the deck and the Hariyama left. No
    // rule benches it toward the out yet (for a goal in the hand neither), a missed line: the
    // reference search benches it, draws 2, then plays the Supporter.
    let s = board(
        MAKUHITA_DRAW_POKEMON,
        &[],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 2)],
    );
    for goal in [count(&[RIOLU], 1, Place::InPlay), in_hand(RIOLU, 1)] {
        let answer = answer_at(&s, &goal, Thinning::All);
        let expected = at_least(drawn_from(&s, 0), 2, 1);
        assert!(
            close(odds_of(&answer), expected),
            "{} vs {expected}",
            odds_of(&answer)
        );
        assert!(odds_of(&answer) <= reference(&s, &goal) + 1e-12);
        assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    }
}

#[test]
fn a_goal_in_the_hand_makes_the_same_plays_from_the_same_rule() {
    // "Mega Lucario ex in hand" on the first board: Makuhita benched and the Energy attached.
    let s = riolu_and_makuhita();
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    let answer = answer_at(&s, &goal, Thinning::All);
    let expected = at_least(drawn_from(&s, 2), 1, 1);
    assert!(
        close(odds_of(&answer), expected),
        "{} vs {expected}",
        odds_of(&answer)
    );
    assert!(close(odds_of(&answer), reference(&s, &goal)));
    let line = best_line(&s, &answer);
    for play in ["bench Makuhita", "attach Basic Fighting Energy"] {
        assert!(line.contains(&play.to_string()), "{line:?}");
    }
    // With the 2 spots the board's "2 Riolu in play" kept, the goal in the hand reads no
    // Bench: Makuhita is benched.
    let s = board(
        SOLROCK,
        &[SOLROCK, SOLROCK, SOLROCK],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 3)],
    );
    let goal = in_hand(RIOLU, 2);
    let answer = answer_at(&s, &goal, Thinning::All);
    let expected = at_least(drawn_from(&s, 1), 3, 2);
    assert!(
        close(odds_of(&answer), expected),
        "{} vs {expected}",
        odds_of(&answer)
    );
    assert_eq!(best_line(&s, &answer)[0], "bench Makuhita");
}
