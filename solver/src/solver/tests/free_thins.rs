//! One thin before a shuffle from the ways left (ticket M6b 51, `docs/solver.md`, rule 3,
//! "Board plays before a shuffle"): a play of a card from the hand before a shuffle-and-draw
//! Supporter is a **free thin** when no way left loses anything by it, the same rule for a goal
//! in the hand and a goal with pieces on the board. Expected odds are closed forms from the card
//! text, and each equals the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76) and Makuhita (MEG-72) are Basics with no Ability;
//! Mega Lucario ex (MEG-77) evolves from Riolu; Solrock (MEG-75) is a Basic used as blank;
//! Hariyama (MEG-73) evolves from Makuhita; Lunatone (MEG-74), Ability Lunar Cycle: "Once during
//! your turn, if you have Solrock in play, you may discard a Basic Fighting Energy card from
//! your hand in order to use this Ability. Draw 3 cards." Poké Pad: search your deck for a Pokémon that
//! doesn't have a Rule Box. The test-only Draw 4 Supporter: "Shuffle your hand into your deck.
//! Then, draw 4 cards."; Makuhita Draw Pokémon: "Once during your turn, if you have Makuhita in
//! play, you may draw 2 cards." The Bench holds 5 Pokémon.
//!
//! Tools and Stadiums (#120): Air Balloon (ASC-181), "The Retreat Cost of the Pokémon this card
//! is attached to is {C}{C} less."; Brave Bangle (WHT-80), a Tool; a Pokémon holds one Tool.
//! Festival Grounds (PRE-108) a Stadium; the test-only
//! Soft Test Stadium: "Each Pokémon in play takes 10 less damage from attacks."; Light Test
//! Stadium: "Each Pokémon in play has a Retreat Cost of {C} less." One Stadium can be played a
//! turn. The test-only Heavy Test Tool: "The Retreat Cost of the Pokémon this card is attached to
//! is {C} more." Riolu (SCR-81) has a Retreat Cost of {C}.
//!
//! **Costly thins** (#121): a play that takes or worsens something a way left could use (the
//! last Bench spot, a Tool slot, the turn's Stadium play, a higher cost), ways being left after
//! it, is valued made and kept, the better kept; one that leaves no way is never made.

use super::can_attack::best_line;
use super::can_attack::{add, decklist};
use super::draw_before_shuffle::{answer_at, reference};
use super::draws_on_pieces::{c, deck_size};
use super::in_play_counts::{and, board, checked, count};
use super::inert::{LUNATONE, SOLROCK, play_first};
use super::turning_off::FESTIVAL_GROUNDS;
use super::*;
use crate::cards::testing::{
    DRAW_4_SUPPORTER, HEAVY_TOOL, LIGHT_STADIUM, MAKUHITA_DRAW_POKEMON, SOFT_STADIUM,
};
use crate::engine::Command;
use crate::engine::Session;
use crate::solver::{GoalAnswer, LineStep, OptionPlay, Place, Thinning};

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
fn a_basic_an_out_requires_in_play_is_benched_and_the_out_used() {
    // Makuhita Draw Pokémon Active: its Ability, an out, requires Makuhita in play, only by name
    // (owner, 2026-12-10): benching it is a free thin while the Bench keeps room. The rules run
    // again after it and use the Ability: draw 2 from the deck (2 Riolu), then the Draw 4 from
    // what is left and the hand but the Supporter. The same for a goal in the hand.
    let s = board(
        MAKUHITA_DRAW_POKEMON,
        &[],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 2)],
    );
    let deck = deck_size(&s);
    let two = 1.0 - c(deck - 2, 2) / c(deck, 2);
    let expected = two + (1.0 - two) * at_least(drawn_from(&s, 1), 2, 1);
    for goal in [count(&[RIOLU], 1, Place::InPlay), in_hand(RIOLU, 1)] {
        let answer = answer_at(&s, &goal, Thinning::All);
        assert!(
            close(odds_of(&answer), expected),
            "{} vs {expected}",
            odds_of(&answer)
        );
        assert!(close(odds_of(&answer), reference(&s, &goal)));
        assert_eq!(best_line(&s, &answer)[0], "bench Makuhita");
    }
}

#[test]
fn a_basic_an_out_requires_in_play_is_benched_and_a_cost_stays_in_the_hand() {
    // Lunatone Active, Solrock and a Basic Fighting Energy in hand. Lunar Cycle (with Solrock
    // in play, discard a Basic Fighting Energy from your hand: draw 3) requires Solrock only by
    // name in play, so Solrock is benched; it requires the Energy as a cost, so the Energy is
    // no thin and isn't attached. The line then uses Lunar Cycle: draw 3 from the deck (3
    // Riolu), then the Draw 4 from what is left and the hand but the Supporter.
    let s = board(
        LUNATONE,
        &[],
        &[DRAW_4_SUPPORTER, SOLROCK, FIGHTING],
        HARIYAMA,
        &[(RIOLU, 3)],
    );
    let deck = deck_size(&s);
    let hand = s.state().players[0].hand.len() as u32;
    let three = 1.0 - c(deck - 3, 3) / c(deck, 3);
    // Draw 4 from: the deck but 3, the hand but Solrock, the Energy and the Supporter, and 3.
    let expected = three + (1.0 - three) * at_least(deck - 3 + hand - 3 + 3, 3, 1);
    for goal in [count(&[RIOLU], 1, Place::InPlay), in_hand(RIOLU, 1)] {
        for thinning in [Thinning::All, Thinning::NoSearches] {
            let answer = answer_at(&s, &goal, thinning);
            assert!(
                close(odds_of(&answer), expected),
                "{} vs {expected}",
                odds_of(&answer)
            );
            assert!(close(odds_of(&answer), reference(&s, &goal)));
            let line = best_line(&s, &answer);
            assert_eq!(line[0], "bench Solrock", "{line:?}");
            assert!(
                !line.contains(&"attach Basic Fighting Energy".to_string()),
                "{line:?}"
            );
        }
        // No thin at "No thinning": Solrock goes back with the hand (no play toward Lunar Cycle
        // either: #122), the Draw 4 from the deck and the hand but the Supporter.
        let none = answer_at(&s, &goal, Thinning::None);
        let unthinned = at_least(drawn_from(&s, 0), 3, 1);
        assert!(
            close(odds_of(&none), unthinned),
            "{} vs {unthinned}",
            odds_of(&none)
        );
        assert_eq!(best_line(&s, &none)[..2], ["Draw 4 Supporter", "draw"]);
    }
}

#[test]
fn a_bench_spot_a_way_after_the_draw_could_use_is_kept_from_a_basic_an_out_requires() {
    // Lunatone Active, 3 Makuhita benched: 2 spots; Solrock in hand, 4 Basic Fighting Energy
    // and 3 Riolu in the deck. "2 Riolu in play" wants both spots after the draw, so Solrock
    // goes back with the hand: Draw 4 from the deck and the hand but the Supporter.
    let s = board(
        LUNATONE,
        &[MAKUHITA, MAKUHITA, MAKUHITA],
        &[DRAW_4_SUPPORTER, SOLROCK],
        HARIYAMA,
        &[(RIOLU, 3), (FIGHTING, 4)],
    );
    let two = count(&[RIOLU], 2, Place::InPlay);
    let answer = answer_at(&s, &two, Thinning::All);
    let expected = at_least(drawn_from(&s, 0), 3, 2);
    assert!(
        close(odds_of(&answer), expected),
        "{} vs {expected}",
        odds_of(&answer)
    );
    assert!(odds_of(&answer) <= reference(&s, &two) + 1e-12);
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    // "Riolu in play" wants one: Solrock takes the other. Draw 4 from n = the deck and the
    // hand but Solrock and the Supporter; with no Riolu but an Energy, Lunar Cycle draws 3 from
    // the n − 4 left.
    let one = count(&[RIOLU], 1, Place::InPlay);
    let answer = answer_at(&s, &one, Thinning::All);
    let n = drawn_from(&s, 1);
    let no_riolu_an_energy = (c(n - 3, 4) - c(n - 7, 4)) / c(n, 4);
    let after = 1.0 - c(n - 7, 3) / c(n - 4, 3);
    let expected = at_least(n, 3, 1) + no_riolu_an_energy * after;
    assert!(
        close(odds_of(&answer), expected),
        "{} vs {expected}",
        odds_of(&answer)
    );
    assert!(odds_of(&answer) <= reference(&s, &one) + 1e-12);
    assert_eq!(best_line(&s, &answer)[..2], ["bench Solrock", "Draw 4 Supporter"]);
}

#[test]
fn one_energy_short_with_one_in_hand_it_is_attached_not_discarded_to_lunar_cycle() {
    // Owner, 2026-12-10: Makuhita Active, Lunatone benched, Solrock, a Basic Fighting Energy and
    // the Draw 4 Supporter in hand. "Makuhita can attack with Corkscrew Punch" ({F}): the line
    // attaches the Energy, and never discards it to Lunar Cycle.
    let s = board(
        MAKUHITA,
        &[LUNATONE],
        &[DRAW_4_SUPPORTER, SOLROCK, FIGHTING],
        HARIYAMA,
        &[(RIOLU, 3)],
    );
    let goal = super::can_attack::can_attack(MAKUHITA, "Corkscrew Punch");
    for thinning in [Thinning::All, Thinning::NoSearches, Thinning::None] {
        let answer = answer_at(&s, &goal, thinning);
        assert!(close(odds_of(&answer), 1.0), "{}", odds_of(&answer));
        assert_eq!(best_line(&s, &answer), ["attach Basic Fighting Energy"]);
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

const AIR_BALLOON: &str = "ASC-181";
const BRAVE_BANGLE: &str = "WHT-80";

/// "Mega Lucario ex in play": its way is Riolu, in play, evolving.
fn lucario_in_play() -> Goal {
    count(&[MEGA_LUCARIO_EX], 1, Place::InPlay)
}

/// The chance 4 cards from `n` hold both of 2 single cards.
fn both(n: u32) -> f64 {
    c(n - 2, 2) / c(n, 4)
}

/// The rules' odds at a level, checked to be `expected` and never above the reference search's.
fn odds_at(s: &Session<'static>, goal: &Goal, thinning: Thinning, expected: f64) -> GoalAnswer {
    let answer = answer_at(s, goal, thinning);
    assert!(
        close(odds_of(&answer), expected),
        "{thinning:?}: {} vs {expected}",
        odds_of(&answer)
    );
    assert!(odds_of(&answer) <= reference(s, goal) + 1e-12);
    answer
}

/// Going second, your turn 2: Riolu Active since turn 1, with `stadium` played on turn 1 and
/// in play; `hand` in the hand (then Hariyama), the deck also holding `deck`; at your commands
/// after a Poké Pad that found nothing.
fn under(stadium: &'static str, hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut opening = vec![RIOLU, stadium, POKE_PAD];
    opening.extend_from_slice(hand);
    opening.resize(7, HARIYAMA);
    let mut list = deck.to_vec();
    add(&mut list, &opening);
    list.retain(|(p, _)| *p != HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    play_first(&mut s, stadium);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn a_tool_that_only_helps_is_attached_on_a_goal_with_pieces_on_the_board() {
    // Air Balloon lowers a Retreat Cost, which can only help (owner, 2026-12-10), and no way
    // reads a Tool: attached before the Draw 4, which draws from one card fewer. The same at
    // "No thinning searches"; none at "No thinning".
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, AIR_BALLOON],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1)],
    );
    let goal = lucario_in_play();
    let expected = at_least(drawn_from(&s, 1), 1, 1);
    let (odds, answer) = checked(&s, &goal, "Mega Lucario ex in play, Air Balloon in hand");
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert_eq!(best_line(&s, &answer)[0], "Air Balloon");
    odds_at(&s, &goal, Thinning::NoSearches, expected);
    let none = odds_at(&s, &goal, Thinning::None, at_least(drawn_from(&s, 0), 1, 1));
    assert_eq!(best_line(&s, &none)[..2], ["Draw 4 Supporter", "draw"]);
}

#[test]
fn a_tool_slot_a_way_reads_is_a_costly_thin() {
    // "Mega Lucario ex in play and Brave Bangle in hand": a way reads Brave Bangle, a Tool. With
    // Riolu alone in play its one slot is the last, so Air Balloon is a costly thin (#121),
    // valued both ways: attached, it thins the deck and Brave Bangle is still only wanted in
    // the hand, so attaching wins: both cards from one card fewer. With Makuhita benched too,
    // one slot stays after Air Balloon: a free thin, no option.
    let goal = and(vec![lucario_in_play(), in_hand(BRAVE_BANGLE, 1)]);
    let deck = [(MEGA_LUCARIO_EX, 1), (BRAVE_BANGLE, 1)];
    let s = board(RIOLU, &[], &[DRAW_4_SUPPORTER, AIR_BALLOON], HARIYAMA, &deck);
    let answer = odds_at(&s, &goal, Thinning::All, both(drawn_from(&s, 1)));
    assert_eq!(best_line(&s, &answer)[0], "Air Balloon");
    assert!(offers_keep(&answer, AIR_BALLOON));
    let s = board(
        RIOLU,
        &[MAKUHITA],
        &[DRAW_4_SUPPORTER, AIR_BALLOON],
        HARIYAMA,
        &deck,
    );
    let answer = odds_at(&s, &goal, Thinning::All, both(drawn_from(&s, 1)));
    assert_eq!(best_line(&s, &answer)[0], "Air Balloon");
    assert!(!offers_keep(&answer, AIR_BALLOON));
}

#[test]
fn a_stadium_no_way_reads_is_played_on_a_goal_with_pieces_on_the_board() {
    // The Soft Test Stadium changes damage only, read by no way this turn: played before the
    // Draw 4. The same at "No thinning searches"; none at "No thinning".
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, SOFT_STADIUM],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1)],
    );
    let goal = lucario_in_play();
    let expected = at_least(drawn_from(&s, 1), 1, 1);
    let (odds, answer) = checked(&s, &goal, "Mega Lucario ex in play, Soft Test Stadium in hand");
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert_eq!(best_line(&s, &answer)[0], "Soft Test Stadium");
    odds_at(&s, &goal, Thinning::NoSearches, expected);
    odds_at(&s, &goal, Thinning::None, at_least(drawn_from(&s, 0), 1, 1));
}

#[test]
fn a_stadium_is_not_played_when_the_goal_needs_the_stadium_play() {
    // "Mega Lucario ex and Festival Grounds in play": the turn's Stadium play is the goal's, so
    // the Soft Test Stadium would leave it no way: never played (#121), it goes back with the
    // hand.
    let goal = and(vec![
        lucario_in_play(),
        count(&[FESTIVAL_GROUNDS], 1, Place::InPlay),
    ]);
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, SOFT_STADIUM],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1), (FESTIVAL_GROUNDS, 1)],
    );
    let answer = odds_at(&s, &goal, Thinning::All, both(drawn_from(&s, 0)));
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    assert!(!offers_keep(&answer, SOFT_STADIUM));
}

#[test]
fn a_stadium_play_another_stadium_could_use_is_a_costly_thin() {
    // A Light Test Stadium in the deck could lower a Retreat Cost once drawn: the turn's
    // Stadium play is something a way could use, so the Soft Test Stadium is a costly thin
    // (#121), valued both ways. No way here retreats: played, it wins, Draw 4 from one card
    // fewer.
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, SOFT_STADIUM],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1), (LIGHT_STADIUM, 1)],
    );
    let answer = odds_at(
        &s,
        &lucario_in_play(),
        Thinning::All,
        at_least(drawn_from(&s, 1), 1, 1),
    );
    assert_eq!(best_line(&s, &answer)[0], "Soft Test Stadium");
    assert!(offers_keep(&answer, SOFT_STADIUM));
}

#[test]
fn a_stadium_is_not_played_over_one_a_way_needs_in_play() {
    // The Light Test Stadium in play lowers the Retreat Cost. With a Stadium in play the ways
    // track every Stadium, as one that may be what blocks, so the Soft Test Stadium is no thin
    // at all, free or costly: it goes back with the hand.
    let s = under(
        LIGHT_STADIUM,
        &[DRAW_4_SUPPORTER, SOFT_STADIUM],
        &[(MEGA_LUCARIO_EX, 1)],
    );
    let answer = odds_at(
        &s,
        &lucario_in_play(),
        Thinning::All,
        at_least(drawn_from(&s, 0), 1, 1),
    );
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    assert!(!offers_keep(&answer, SOFT_STADIUM));
}

// Costly thins (#121): a play of a card no way wants that takes or worsens something a way
// could use, ways being left after it, is valued made and kept, the better kept. One that leaves
// no way is never made.

/// Whether the answer's tree offers keeping the print for the shuffle anywhere.
fn offers_keep(answer: &GoalAnswer, print: &str) -> bool {
    fn walk(step: &LineStep, print: &str) -> bool {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => walk(next, print),
            LineStep::Options { options, .. } => options
                .iter()
                .any(|o| (o.play == OptionPlay::Keep && o.print == print) || walk(&o.line, print)),
            LineStep::Chance { outcomes, .. } => outcomes
                .iter()
                .any(|o| o.next.as_ref().is_some_and(|next| walk(next, print))),
            LineStep::End { .. } => false,
        }
    }
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    walk(&tree.root, print)
}

/// Riolu Active since your first turn, Lunatone and 2 Riolu on the Bench, a Makuhita benched
/// this turn: one spot left; the Draw 4 Supporter, a Makuhita and a Hariyama (which nothing in
/// play can evolve into) in hand, the deck holding one Mega Lucario ex and `solrock` Solrock and
/// `energy` Basic Fighting Energy (then Hariyama).
fn one_spot_left(solrock: u32, energy: u32) -> Session<'static> {
    let mut s = board(
        RIOLU,
        &[LUNATONE, RIOLU, RIOLU],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        MAKUHITA,
        &[(MEGA_LUCARIO_EX, 1), (SOLROCK, solrock), (FIGHTING, energy)],
    );
    let card = s.state().players[0]
        .hand
        .iter()
        .copied()
        .find(|&id| s.state().print_of(id) == Some(MAKUHITA))
        .unwrap();
    s.submit(Command::PlayBasic { card }).unwrap();
    assert_eq!(s.state().players[0].bench.len(), 4);
    s
}

/// The chance `k` cards from `n` hold at least one of `outs`.
fn any_of(n: u32, outs: u32, k: u32) -> f64 {
    1.0 - c(n - outs, k) / c(n, k)
}

#[test]
fn the_last_bench_spot_is_valued_both_ways_each_winning_once() {
    // The owner's example: one spot left and Makuhita in the hand; a Solrock the Draw 4 could
    // draw would take that spot and turn Lunar Cycle on (discard a Basic Fighting Energy from
    // the hand: draw 3) for Mega Lucario ex. Benching Makuhita thins the hand and gives up that
    // way: both lines are valued. The line rules don't bench a Solrock drawn by the Supporter
    // toward Lunar Cycle (#122; the reference search does), so here benching wins: Mega Lucario
    // ex in the Draw 4 from n − 1, kept from n. The same for the goal in the hand.
    let s = one_spot_left(1, 1);
    let n = drawn_from(&s, 0);
    assert!(any_of(n - 1, 1, 4) > any_of(n, 1, 4));
    for goal in [lucario_in_play(), in_hand(MEGA_LUCARIO_EX, 1)] {
        for thinning in [Thinning::All, Thinning::NoSearches] {
            let answer = odds_at(&s, &goal, thinning, any_of(n - 1, 1, 4));
            let line = best_line(&s, &answer);
            assert_eq!(line[0], "bench Makuhita", "{line:?}");
            assert!(offers_keep(&answer, MAKUHITA), "{line:?}");
        }
        // No thin at "No thinning": Makuhita goes back with the hand.
        let none = odds_at(&s, &goal, Thinning::None, any_of(n, 1, 4));
        assert!(!offers_keep(&none, MAKUHITA));
        assert_eq!(best_line(&s, &none)[..2], ["Draw 4 Supporter", "draw"]);
    }
    // "Mega Lucario ex in play, or Solrock in play": the other alternative wants the spot after
    // the draw. Benched, only Mega Lucario ex from n − 1; kept, either from n (the draw chooses
    // the alternative again): keeping wins.
    let s = one_spot_left(1, 0);
    let goal = Goal::Or {
        parts: vec![lucario_in_play(), count(&[SOLROCK], 1, Place::InPlay)],
    };
    let n = drawn_from(&s, 0);
    let (kept, benched) = (any_of(n, 2, 4), any_of(n - 1, 1, 4));
    assert!(kept > benched);
    for thinning in [Thinning::All, Thinning::NoSearches] {
        let answer = odds_at(&s, &goal, thinning, kept);
        let line = best_line(&s, &answer);
        assert_eq!(line[..2], ["Draw 4 Supporter", "draw"], "{line:?}");
        assert!(offers_keep(&answer, MAKUHITA), "{line:?}");
    }
    let none = odds_at(&s, &goal, Thinning::None, kept);
    assert!(!offers_keep(&none, MAKUHITA));
}

#[test]
fn a_tool_that_hurts_one_way_of_two_is_attached_when_the_thin_is_worth_more() {
    // Riolu (SCR-81, Retreat Cost {C}) alone in play, the Draw 4 Supporter and the Heavy Test
    // Tool ("Retreat Cost {C} more") in hand. "Mega Lucario ex in play, or Makuhita in the
    // Active Spot": the Tool on Riolu ends the retreat way (one attachment can't pay {C}{C}),
    // the evolution way is left. Kept: Mega Lucario ex in the Draw 4 from n, or none and both
    // Makuhita and the Energy (bench, attach, retreat). Attached: Mega Lucario ex from n − 1.
    // One Mega Lucario ex: keeping wins; four: attaching wins.
    const RIOLU_SCR: &str = "SCR-81";
    let goal = Goal::Or {
        parts: vec![lucario_in_play(), count(&[MAKUHITA], 1, Place::Active)],
    };
    for (lucario, attach_wins) in [(1, false), (4, true)] {
        let s = board(
            RIOLU_SCR,
            &[],
            &[DRAW_4_SUPPORTER, HEAVY_TOOL],
            HARIYAMA,
            &[(MEGA_LUCARIO_EX, lucario), (MAKUHITA, 1), (FIGHTING, 1)],
        );
        let n = drawn_from(&s, 0);
        let kept = any_of(n, lucario, 4) + c(n - lucario - 2, 2) / c(n, 4);
        let attached = any_of(n - 1, lucario, 4);
        assert_eq!(attached > kept, attach_wins, "{attached} vs {kept}");
        let answer = odds_at(&s, &goal, Thinning::All, attached.max(kept));
        let line = best_line(&s, &answer);
        assert_eq!(line[0] == "Heavy Test Tool", attach_wins, "{line:?}");
        assert!(offers_keep(&answer, HEAVY_TOOL), "{line:?}");
        let none = odds_at(&s, &goal, Thinning::None, kept);
        assert!(!offers_keep(&none, HEAVY_TOOL));
    }
}

#[test]
fn a_play_that_leaves_no_way_is_never_made() {
    // Solrock Active, 3 Solrock benched: 2 spots. "2 Riolu in play" with none in play needs
    // both: benching Makuhita would leave the goal no way, so it is never made, not even as an
    // option (#121): Makuhita goes back with the hand.
    let s = board(
        SOLROCK,
        &[SOLROCK, SOLROCK, SOLROCK],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 3)],
    );
    let two = count(&[RIOLU], 2, Place::InPlay);
    let answer = odds_at(&s, &two, Thinning::All, at_least(drawn_from(&s, 0), 3, 2));
    assert!(!offers_keep(&answer, MAKUHITA));
    assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
}
