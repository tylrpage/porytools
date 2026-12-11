//! One Tool and Stadium thin rule for every goal, judged by what the card does (#127,
//! `docs/solver.md`, rule 3, "Board plays before a shuffle"): before a shuffle-and-draw
//! Supporter, a Tool or a Stadium with a card file is a free thin unless, applied by the
//! engine on this board, it lowers what a way left can do; a Stadium thin is held back only for
//! another Stadium that is a way; a Stadium in play is replaced free, costly or never like any
//! other play; and a thin is refused for recovery only when a recovery out not spent could take
//! back a card a way wants. Expected odds are closed forms from the card text, each never above
//! the reference search's.
//!
//! The cards, from their text (and `free_thins.rs`, `turning_off.rs`): Nighttime Mine (ASC-197):
//! "Attacks used by each Tera Pokémon in play (both yours and your opponent's) cost {C} more.";
//! Festival Grounds (PRE-108): "Each Pokémon that has any Energy attached (both yours and your
//! opponent's) recovers from all Special Conditions and can't be affected by any Special
//! Conditions."; the test-only Tera Test Pokémon, a Basic Tera Pokémon, Tera Tackle {C}{C}; the
//! test-only Soft Test Stadium (each Pokémon takes 10 less damage) and Light Test Stadium (each
//! Pokémon's Retreat Cost is {C} less); Riolu (SCR-81) Retreat Cost {C}; Riolu (MEG-76) Retreat
//! Cost {C}{C}; Switch: switch your Active Pokémon with 1 of your Benched Pokémon; Night
//! Stretcher (ASC-196): put a Pokémon or a Basic Energy card from your discard pile into your
//! hand; Air Balloon (ASC-181): the Retreat Cost of the Pokémon it is attached to is {C}{C}
//! less. One Stadium can be played a turn; the Draw 4 Supporter shuffles the hand into the deck
//! and draws 4.

use super::can_attack::{active, add, attach, best_line, can_attack, decklist};
use super::draw_before_shuffle::{answer_at, reference};
use super::draws_on_pieces::c;
use super::free_thins::{
    AIR_BALLOON, any_of, at_least, drawn_from, lucario_in_play, odds_at, odds_of, offers_keep, one_spot_left,
    under,
};
use super::in_play_counts::{and, board, count};
use super::inert::play_first;
use super::turning_off::{FESTIVAL_GROUNDS, NIGHTTIME_MINE};
use super::*;
use crate::cards::testing::{
    DRAW_4_SUPPORTER, LIGHT_STADIUM, SOFT_STADIUM, TERA_POKEMON, in_hand as hand_ids, next_turn,
    with_conditions,
};
use crate::engine::{Command, Session};
use crate::game::action::ConditionKind;
use crate::solver::{Place, Thinning};

const NIGHT_STRETCHER: &str = "ASC-196";

/// The chance 4 cards from `n` hold none of `none`, at least one of `a` and at least one of
/// `b` (three disjoint sets of cards).
fn none_and_both(n: u32, none: u32, a: u32, b: u32) -> f64 {
    let m = n - none;
    (c(m, 4) - c(m - a, 4) - c(m - b, 4) + c(m - a - b, 4)) / c(n, 4)
}

/// Riolu Active since your first turn, the Draw 4 Supporter and `stadium` in hand, one Mega
/// Lucario ex in the deck.
fn riolu_with(stadium: &'static str) -> Session<'static> {
    board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, stadium],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1)],
    )
}

#[test]
fn a_goal_in_the_hand_and_a_goal_on_the_board_both_play_a_harmless_stadium() {
    // The Soft Test Stadium changes damage only: no way loses anything, so both goals play it
    // before the Draw 4, one rule (#127; until then a goal in the hand played no Stadium).
    let s = riolu_with(SOFT_STADIUM);
    let expected = at_least(drawn_from(&s, 1), 1, 1);
    for goal in [lucario_in_play(), in_hand(MEGA_LUCARIO_EX, 1)] {
        let answer = odds_at(&s, &goal, Thinning::All, expected);
        assert!(close(odds_of(&answer), reference(&s, &goal)));
        assert_eq!(best_line(&s, &answer)[0], "Soft Test Stadium");
        assert!(!offers_keep(&answer, SOFT_STADIUM));
        // The same at "No thinning searches"; none at "No thinning".
        odds_at(&s, &goal, Thinning::NoSearches, expected);
        odds_at(&s, &goal, Thinning::None, at_least(drawn_from(&s, 0), 1, 1));
    }
}

#[test]
fn nighttime_mine_with_no_tera_pokemon_is_a_free_thin() {
    // No Tera Pokémon in the decklist: the Mine raises no cost a way pays, so it is played
    // before the Draw 4, for a goal on the board and one in the hand.
    let s = riolu_with(NIGHTTIME_MINE);
    let expected = at_least(drawn_from(&s, 1), 1, 1);
    for goal in [lucario_in_play(), in_hand(MEGA_LUCARIO_EX, 1)] {
        let answer = odds_at(&s, &goal, Thinning::All, expected);
        assert_eq!(best_line(&s, &answer)[0], "Nighttime Mine");
        assert!(!offers_keep(&answer, NIGHTTIME_MINE));
    }
}

#[test]
fn nighttime_mine_is_not_played_when_a_way_attacks_with_a_tera_pokemon() {
    // The Tera Test Pokémon Active with one Fighting Energy (attached on your first turn), the
    // attachment unused: Tera Tackle {C}{C} is one unit short, which a Basic Fighting Energy
    // the Draw 4 brings fills. The Mine would make it {C}{C}{C}, two short with one attachment:
    // no way left, so it is never played, not even as an option.
    let hand = [TERA_POKEMON, FIGHTING, POKE_PAD, DRAW_4_SUPPORTER, NIGHTTIME_MINE];
    let mut list = vec![(FIGHTING, 4)];
    add(&mut list, &hand);
    let mut opening = hand.to_vec();
    opening.resize(7, HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let tera = active(&s);
    attach(&mut s, FIGHTING, tera);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    let goal = can_attack(TERA_POKEMON, "Tera Tackle");
    let answer = odds_at(&s, &goal, Thinning::All, at_least(drawn_from(&s, 0), 4, 1));
    assert!(close(odds_of(&answer), reference(&s, &goal)));
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    assert!(!offers_keep(&answer, NIGHTTIME_MINE));
}

#[test]
fn festival_grounds_is_a_free_thin_unless_the_goal_needs_the_stadium_play() {
    // Festival Grounds only cures (a restriction that can only help): with no way needing the
    // turn's Stadium play it is played before the Draw 4.
    let s = riolu_with(FESTIVAL_GROUNDS);
    let answer = odds_at(
        &s,
        &lucario_in_play(),
        Thinning::All,
        at_least(drawn_from(&s, 1), 1, 1),
    );
    assert_eq!(best_line(&s, &answer)[0], "Festival Grounds");
    assert!(!offers_keep(&answer, FESTIVAL_GROUNDS));
    // "Mega Lucario ex and Light Test Stadium in play": the turn's Stadium play is the goal's,
    // so Festival Grounds would leave it no way: never played, it goes back with the hand.
    let goal = and(vec![lucario_in_play(), count(&[LIGHT_STADIUM], 1, Place::InPlay)]);
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, FESTIVAL_GROUNDS],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1), (LIGHT_STADIUM, 1)],
    );
    let n = drawn_from(&s, 0);
    let answer = odds_at(&s, &goal, Thinning::All, c(n - 2, 2) / c(n, 4));
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    assert!(!offers_keep(&answer, FESTIVAL_GROUNDS));
}

// A Stadium in play is replaced free, costly or never (#127).

#[test]
fn a_stadium_over_one_a_way_reads_is_a_costly_thin() {
    // The Light Test Stadium in play makes Riolu's (MEG-76) Retreat Cost {C}. "Mega Lucario ex
    // in play, or Makuhita in the Active Spot": replacing it ends the retreat way (one
    // attachment can't pay {C}{C}), the evolution way is left, so the Soft Test Stadium is a
    // costly thin, valued both ways. Kept: Mega Lucario ex in the Draw 4 from n, or none and
    // both Makuhita and the Energy (bench, attach, retreat). Played: Mega Lucario ex from
    // n − 1. One Mega Lucario ex: keeping wins; four: playing wins.
    let goal = Goal::Or {
        parts: vec![lucario_in_play(), count(&[MAKUHITA], 1, Place::Active)],
    };
    for (lucario, play_wins) in [(1, false), (4, true)] {
        let s = under(
            LIGHT_STADIUM,
            &[DRAW_4_SUPPORTER, SOFT_STADIUM],
            &[(MEGA_LUCARIO_EX, lucario), (MAKUHITA, 1), (FIGHTING, 1)],
        );
        let n = drawn_from(&s, 0);
        let kept = any_of(n, lucario, 4) + c(n - lucario - 2, 2) / c(n, 4);
        let played = any_of(n - 1, lucario, 4);
        assert_eq!(played > kept, play_wins, "{played} vs {kept}");
        let answer = odds_at(&s, &goal, Thinning::All, played.max(kept));
        let line = best_line(&s, &answer);
        assert_eq!(line[0] == "Soft Test Stadium", play_wins, "{line:?}");
        assert!(offers_keep(&answer, SOFT_STADIUM), "{line:?}");
    }
}

#[test]
fn a_stadium_over_the_goals_stadium_is_never_played() {
    // "Mega Lucario ex and Light Test Stadium in play" with the Light Test Stadium in play:
    // replacing it leaves the goal no way, so the Soft Test Stadium is never played.
    let goal = and(vec![lucario_in_play(), count(&[LIGHT_STADIUM], 1, Place::InPlay)]);
    let s = under(
        LIGHT_STADIUM,
        &[DRAW_4_SUPPORTER, SOFT_STADIUM],
        &[(MEGA_LUCARIO_EX, 1)],
    );
    let answer = odds_at(&s, &goal, Thinning::All, any_of(drawn_from(&s, 0), 1, 4));
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    assert!(!offers_keep(&answer, SOFT_STADIUM));
}

// Another Stadium as a way.

/// Going second: the Tera Test Pokémon Active; on your first turn a Fighting Energy onto it and
/// Nighttime Mine played; on your second a second one (the attachment used). Under the Mine
/// Tera Tackle costs {C}{C}{C}, one unit short. `asleep`: the Tera Test Pokémon is Asleep.
/// After a Poké Pad that found nothing; in hand the Draw 4 Supporter and the Soft Test Stadium,
/// the deck holding `festival` Festival Grounds.
fn tera_under_the_mine(asleep: bool, festival: u32) -> Session<'static> {
    let hand = [DRAW_4_SUPPORTER, SOFT_STADIUM];
    let mut list = vec![
        (TERA_POKEMON, 1),
        (NIGHTTIME_MINE, 1),
        (FIGHTING, 2),
        (POKE_PAD, 1),
        (FESTIVAL_GROUNDS, festival),
    ];
    add(&mut list, &hand);
    let mut opening = vec![TERA_POKEMON, NIGHTTIME_MINE, FIGHTING, POKE_PAD];
    opening.extend_from_slice(&hand);
    opening.resize(7, HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let tera = active(&s);
    attach(&mut s, FIGHTING, tera);
    let mine = hand_ids(&s, NIGHTTIME_MINE)[0];
    s.submit(Command::PlayCard { card: mine }).unwrap();
    next_turn(&mut s, FIGHTING);
    attach(&mut s, FIGHTING, tera);
    if asleep {
        s = with_conditions(&s, tera, &[ConditionKind::Asleep]);
    }
    play_first(&mut s, POKE_PAD);
    s
}

/// Whether the answer's first decision offers playing the print and also a line that plays
/// the Draw 4 Supporter first.
fn first_offers_both(s: &Session<'static>, answer: &crate::solver::GoalAnswer, print: &str) -> bool {
    let crate::solver::GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let crate::solver::LineStep::Options { options, .. } = &tree.root else {
        return false;
    };
    let _ = s;
    options.iter().any(|o| o.print == print) && options.iter().any(|o| o.print == DRAW_4_SUPPORTER)
}

#[test]
fn a_stadium_way_in_the_hand_and_another_in_the_deck_are_valued_both_ways() {
    // "Tera Test Pokémon can attack with Tera Tackle". The Soft Test Stadium in hand is a way
    // (it replaces the Mine), and so is Festival Grounds in the deck (it replaces the Mine too,
    // and cures a Pokémon with Energy attached). Both lines are valued (#127): the Stadium played
    // now, or the turn's Stadium play kept for the one the draw may bring. Awake, playing wins:
    // the goal at once. Asleep, keeping wins: Festival Grounds in the Draw 4 from n, where the
    // Soft Test Stadium leaves it asleep. Each equal to the reference search.
    let goal = can_attack(TERA_POKEMON, "Tera Tackle");
    for asleep in [false, true] {
        let s = tera_under_the_mine(asleep, 3);
        let expected = if asleep {
            any_of(drawn_from(&s, 0), 3, 4)
        } else {
            1.0
        };
        let answer = odds_at(&s, &goal, Thinning::All, expected);
        assert!(close(odds_of(&answer), reference(&s, &goal)));
        if asleep {
            assert!(first_offers_both(&s, &answer, SOFT_STADIUM));
        }
        let line = best_line(&s, &answer);
        assert_eq!(line[0] == "Soft Test Stadium", !asleep, "{line:?}");
    }
}

// #121's Bench example (#122 benches a drawn Solrock toward Lunar Cycle).

#[test]
fn keeping_the_last_bench_spot_for_a_drawn_solrock_wins() {
    // One spot left and Makuhita in the hand; a Solrock the Draw 4 draws would take that spot
    // and turn Lunar Cycle on (discard a Basic Fighting Energy from the hand: draw 3) for Mega
    // Lucario ex. With 3 Solrock and 4 Basic Fighting Energy in the deck, keeping the spot wins:
    // kept, Mega Lucario ex in the Draw 4 from n, or none but a Solrock and an Energy, then
    // Lunar Cycle's 3 from the n − 4 left; benched, Mega Lucario ex from n − 1.
    let s = one_spot_left(3, 4);
    let n = drawn_from(&s, 0);
    let benched = any_of(n - 1, 1, 4);
    let kept = any_of(n, 1, 4) + none_and_both(n, 1, 3, 4) * any_of(n - 4, 1, 3);
    assert!(kept > benched, "{kept} vs {benched}");
    for goal in [lucario_in_play(), in_hand(MEGA_LUCARIO_EX, 1)] {
        let answer = odds_at(&s, &goal, Thinning::All, kept);
        let line = best_line(&s, &answer);
        assert_eq!(line[..2], ["Draw 4 Supporter", "draw"], "{line:?}");
        assert!(offers_keep(&answer, MAKUHITA), "{line:?}");
    }
}

// Recovery, read from the outs not spent (#56's seams).

#[test]
fn a_recovery_out_that_takes_back_nothing_a_way_wants_refuses_no_thin() {
    // Riolu Active; "Riolu in hand", Air Balloon in hand, Night Stretcher in the deck: attaching Air Balloon
    // puts nothing a way wants in the discard pile, so it is a free thin (until #127 the
    // decklist's Night Stretcher alone refused it). Draw 4 from one card fewer.
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, AIR_BALLOON],
        HARIYAMA,
        &[(RIOLU, 3), (NIGHT_STRETCHER, 1)],
    );
    let goal = in_hand(RIOLU, 1);
    let answer = odds_at(&s, &goal, Thinning::All, at_least(drawn_from(&s, 1), 3, 1));
    assert!(close(odds_of(&answer), reference(&s, &goal)));
    assert_eq!(best_line(&s, &answer)[0], "Air Balloon");
    assert!(!offers_keep(&answer, AIR_BALLOON));
}

#[test]
fn the_energy_a_retreat_would_discard_taken_back_by_a_recovery_out_refuses_the_free_thin() {
    // Makuhita Active with a Basic Fighting Energy (attached this turn), Riolu on the Bench;
    // Night Stretcher, Air Balloon and the Draw 4 in hand. "Basic Fighting Energy in hand": a
    // retreat discards the Energy and Night Stretcher, an out not spent, could take it back.
    // Air Balloon makes the retreat free, so it is not a free thin: valued both ways.
    let mut s = board(
        MAKUHITA,
        &[RIOLU],
        &[DRAW_4_SUPPORTER, AIR_BALLOON, NIGHT_STRETCHER, FIGHTING],
        HARIYAMA,
        &[(FIGHTING, 3)],
    );
    let onto = active(&s);
    attach(&mut s, FIGHTING, onto);
    let goal = in_hand(FIGHTING, 1);
    let answer = answer_at(&s, &goal, Thinning::All);
    assert!(odds_of(&answer) <= reference(&s, &goal) + 1e-12);
    assert!(offers_keep(&answer, AIR_BALLOON), "{:?}", best_line(&s, &answer));
}
