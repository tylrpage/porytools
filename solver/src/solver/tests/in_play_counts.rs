//! In play counts above 1 (ticket M6b 36, `docs/solver.md`, "Several board parts in one `and`",
//! "The list"): an In play part of N is N wanted Pokémon of its group at its place, each met by a
//! Pokémon of its own. The ones in play count; the rest are put into play by the In play piece's
//! ways. A count the Bench can't hold is 0%, the In play piece named with its number. Each board
//! is small and the rules' odds are checked against the reference search's; each prints its
//! positions.
//!
//! The cards, from their text: Riolu (MEG-76), Makuhita (MEG-72) and Solrock (MEG-75) are Basics;
//! Mega Lucario ex (MEG-77) evolves from Riolu, Mega Brave {F}{F}; Riolu's Retreat Cost is 2.
//! Poké Pad: search your deck for a Pokémon that doesn't have a Rule Box. Switch switches your
//! Active with 1 of your Benched Pokémon. The test-only Draw 4 Supporter: "Shuffle your hand into
//! your deck. Then, draw 4 cards." The Bench holds 5 Pokémon.

use super::can_attack::{add, best_line, can_attack, competing_of, decklist, lucario, no_way_of};
use super::draws_on_pieces::{c, deck_size};
use super::inert::{SOLROCK, SWITCH, play_first};
use super::line_rules::question;
use super::*;
use crate::cards::testing::DRAW_4_SUPPORTER;
use crate::engine::Session;
use crate::solver::{Attempt, GoalAnswer, NoWay, Piece, Place, rules_attempt};

pub(super) fn and(parts: Vec<Goal>) -> Goal {
    Goal::And { parts }
}

/// At least `at_least` of the prints at the place.
pub(super) fn count(prints: &[&str], at_least: u32, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: Vec::new(),
            prints: prints.iter().map(|p| p.to_string()).collect(),
        },
        at_least,
        place,
    }
}

/// The rules' answer and positions, after checking its odds equal the reference search's.
pub(super) fn checked(s: &Session<'static>, goal: &Goal, board: &str) -> (f64, GoalAnswer) {
    let record = s.record().clone();
    let (answer, positions) = match rules_attempt(&question(&record, goal), u64::MAX).unwrap() {
        Attempt::Answer { answer, positions } => (answer, positions),
        other => panic!("{board}: {other:?}"),
    };
    let GoalAnswer::Odds { odds, .. } = &answer else {
        panic!("{board}: already true");
    };
    let reference = odds_at(&record, record.main_line_end(), goal);
    assert!(
        close(*odds, reference),
        "{board}: {odds} by the rules vs {reference}"
    );
    eprintln!("{board}: {odds} in {positions} positions");
    (*odds, answer)
}

/// Going second, your turn 2: `active` Active, `bench` on the Bench since turn 1, `hand` in the
/// hand (then Hariyama), `draw` drawn this turn, the deck also holding `deck`; at your commands
/// after a Poké Pad that found nothing (the prizes known).
pub(super) fn board(
    active: &'static str,
    bench: &[&'static str],
    hand: &[&'static str],
    draw: &'static str,
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut opening = vec![active];
    opening.extend_from_slice(bench);
    opening.push(POKE_PAD);
    opening.extend_from_slice(hand);
    assert!(opening.len() <= 7);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut list = deck.to_vec();
    add(&mut list, &opening);
    if draw != HARIYAMA {
        add(&mut list, &[draw]);
    }
    list.retain(|(p, _)| *p != HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench.len(), &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, draw);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn two_riolu_one_in_play_and_one_behind_a_search() {
    let s = board(MAKUHITA, &[RIOLU], &[POKE_PAD], HARIYAMA, &[(RIOLU, 1)]);
    let goal = count(&[RIOLU], 2, Place::InPlay);
    let (odds, answer) = checked(&s, &goal, "2 Riolu, one in play, Poké Pad");
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer)[0], "Poké Pad");
    assert!(best_line(&s, &answer).contains(&"bench Riolu".to_string()));
    // On the Bench too, and with both Riolu in the hand benched at once.
    checked(
        &s,
        &count(&[RIOLU], 2, Place::Bench),
        "2 Riolu on the Bench, Poké Pad",
    );
    let s = board(MAKUHITA, &[], &[RIOLU, RIOLU], HARIYAMA, &[]);
    let (odds, answer) = checked(&s, &goal, "2 Riolu in the hand");
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["bench Riolu", "bench Riolu"]);
}

#[test]
fn two_riolu_with_the_draw_4_supporter() {
    for riolu in [1, 2] {
        // Solrock Active: no Hariyama can evolve it as a thin before the shuffle.
        let s = board(
            SOLROCK,
            &[RIOLU],
            &[DRAW_4_SUPPORTER],
            HARIYAMA,
            &[(RIOLU, riolu)],
        );
        let goal = count(&[RIOLU], 2, Place::InPlay);
        let board = format!("2 Riolu, one in play, {riolu} in the deck, the Draw 4 Supporter");
        let (odds, answer) = checked(&s, &goal, &board);
        // The hand is the Supporter and Hariyama: they go back.
        let n = deck_size(&s) + s.state().players[0].hand.len() as u32 - 1;
        let expected = 1.0 - c(n - riolu, 4) / c(n, 4);
        assert!(close(odds, expected), "{riolu} Riolu: {odds} vs {expected}");
        assert_eq!(best_line(&s, &answer)[..2], ["Draw 4 Supporter", "draw"]);
    }
    // None in play: both from the draw.
    let s = board(SOLROCK, &[], &[DRAW_4_SUPPORTER], HARIYAMA, &[(RIOLU, 3)]);
    checked(
        &s,
        &count(&[RIOLU], 2, Place::InPlay),
        "2 Riolu, 3 in the deck, the Draw 4 Supporter",
    );
}

#[test]
fn three_basic_pokemon_in_play() {
    // Makuhita Active, Riolu in the hand, Solrock behind Poké Pad.
    let basics = [RIOLU, MAKUHITA, SOLROCK];
    let s = board(MAKUHITA, &[], &[RIOLU, POKE_PAD], HARIYAMA, &[(SOLROCK, 1)]);
    let (odds, answer) = checked(&s, &count(&basics, 3, Place::InPlay), "3 Basic Pokémon");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    for play in ["bench Riolu", "Poké Pad", "bench Solrock"] {
        assert!(line.contains(&play.to_string()), "{play} not in {line:?}");
    }
    // On the Bench, Makuhita Active doesn't count: one short.
    let (odds, _) = checked(
        &s,
        &count(&basics, 3, Place::Bench),
        "3 Basic Pokémon on the Bench",
    );
    assert_eq!(odds, 0.0);
    // With the Draw 4 Supporter instead of Poké Pad.
    let s = board(
        MAKUHITA,
        &[],
        &[RIOLU, DRAW_4_SUPPORTER],
        HARIYAMA,
        &[(SOLROCK, 2)],
    );
    checked(
        &s,
        &count(&basics, 3, Place::InPlay),
        "3 Basic Pokémon, the Draw 4 Supporter",
    );
}

#[test]
fn a_count_with_can_attack_in_an_and() {
    // Riolu Active, Mega Lucario ex Benched short one Fighting: Poké Pad finds the third Riolu,
    // it is benched, Switch and the attachment. The Riolu Active and the new one are the 2.
    let goal = and(vec![
        count(&[RIOLU], 2, Place::InPlay),
        can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
    ]);
    let s = lucario(1, &[SWITCH, POKE_PAD], &[(RIOLU, 1)]);
    let (odds, answer) = checked(&s, &goal, "2 Riolu and Can attack, Poké Pad");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    for play in [
        "Poké Pad",
        "bench Riolu",
        "Switch",
        "attach Basic Fighting Energy",
    ] {
        assert!(line.contains(&play.to_string()), "{play} not in {line:?}");
    }
    // With the Draw 4 Supporter for the Riolu.
    let s = lucario(1, &[SWITCH, DRAW_4_SUPPORTER], &[(RIOLU, 2)]);
    checked(&s, &goal, "2 Riolu and Can attack, the Draw 4 Supporter");
}

#[test]
fn evolving_a_riolu_that_counts_is_an_option() {
    // Solrock Active, two Riolu benched last turn, Mega Lucario ex and a Riolu in the hand:
    // evolving one takes it away from "2 Riolu in play", the new Riolu is benched.
    let goal = and(vec![
        count(&[RIOLU], 2, Place::InPlay),
        count(&[MEGA_LUCARIO_EX], 1, Place::InPlay),
    ]);
    let s = board(SOLROCK, &[RIOLU, RIOLU], &[MEGA_LUCARIO_EX, RIOLU], HARIYAMA, &[]);
    let (odds, answer) = checked(&s, &goal, "2 Riolu and Mega Lucario ex");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    for play in ["evolve into Mega Lucario ex", "bench Riolu"] {
        assert!(line.contains(&play.to_string()), "{play} not in {line:?}");
    }
    // With no Riolu to bench, evolving one leaves 1: 0%.
    let s = board(SOLROCK, &[RIOLU, RIOLU], &[MEGA_LUCARIO_EX], HARIYAMA, &[]);
    assert_eq!(checked(&s, &goal, "2 Riolu and Mega Lucario ex, no Riolu").0, 0.0);
}

#[test]
fn more_than_the_bench_holds_is_0_naming_the_in_play_piece() {
    // The Riolu on the Bench counts: the piece names how many more (M6b 45).
    let s = board(MAKUHITA, &[RIOLU], &[RIOLU, RIOLU], HARIYAMA, &[(RIOLU, 3)]);
    for (goal, n) in [
        (count(&[RIOLU], 6, Place::Bench), 5),
        (count(&[RIOLU], 7, Place::InPlay), 6),
    ] {
        let (odds, answer) = checked(&s, &goal, "more than the Bench holds");
        assert_eq!(odds, 0.0);
        assert_eq!(
            no_way_of(&answer),
            Some(NoWay {
                name: "Riolu".into(),
                part: 0,
                piece: Piece::InPlay { count: n, more: true },
            })
        );
        assert_eq!(competing_of(&answer), []);
    }
}

#[test]
fn two_riolu_with_one_bench_place_name_the_in_play_piece() {
    // Four Makuhita on the Bench: one place for two Riolu.
    let s = board(
        MAKUHITA,
        &[MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA],
        &[RIOLU],
        RIOLU,
        &[],
    );
    let (odds, answer) = checked(&s, &count(&[RIOLU], 2, Place::InPlay), "2 Riolu, one place");
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Riolu".into(),
            part: 0,
            piece: Piece::InPlay {
                count: 2,
                more: false
            },
        })
    );
    assert_eq!(competing_of(&answer), []);
}

#[test]
fn the_web_fixture_of_a_count_board_is_current() {
    // `solver-in-play-count-board.json`: the web's end to end In play count test. "2 Riolu in
    // play" with one on the Bench and one behind Poké Pad, 100%.
    let s = board(MAKUHITA, &[RIOLU], &[POKE_PAD], HARIYAMA, &[(RIOLU, 1)]);
    assert_eq!(
        checked(&s, &count(&[RIOLU], 2, Place::InPlay), "the web's count board").0,
        1.0
    );
    super::line_rules::fixture("solver-in-play-count-board.json", s.record().to_json());
}

/// The one piece a 0% answer names, after checking the odds.
fn named(s: &Session<'static>, goal: &Goal, board: &str) -> Option<NoWay> {
    let (odds, answer) = checked(s, goal, board);
    assert_eq!(odds, 0.0, "{board}");
    assert_eq!(competing_of(&answer), [], "{board}");
    no_way_of(&answer)
}

fn in_play_piece(name: &str, part: u32, count: u32, more: bool) -> Option<NoWay> {
    Some(NoWay {
        name: name.into(),
        part,
        piece: Piece::InPlay { count, more },
    })
}

#[test]
fn three_riolu_with_one_in_play_and_one_place_name_the_two_missing() {
    // M6b 45: the Riolu on the Bench counts, two more need a place each and one is free.
    let full = [RIOLU, MAKUHITA, MAKUHITA, MAKUHITA];
    let s = board(MAKUHITA, &full, &[RIOLU], RIOLU, &[]);
    let goal = count(&[RIOLU], 3, Place::InPlay);
    assert_eq!(
        named(&s, &goal, "3 Riolu, one in play, one place"),
        in_play_piece("Riolu", 0, 2, true)
    );
    // None in play: the part's number, no "more".
    let full = [MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA];
    let s = board(MAKUHITA, &full, &[RIOLU], RIOLU, &[(RIOLU, 1)]);
    assert_eq!(
        named(&s, &goal, "3 Riolu, none in play, one place"),
        in_play_piece("Riolu", 0, 3, false)
    );
}

#[test]
fn a_group_part_names_its_part() {
    // M6b 45: the goal's second part, Riolu or Solrock on the Bench, two for one place.
    let full = [MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA];
    let s = board(MAKUHITA, &full, &[RIOLU], SOLROCK, &[]);
    let goal = and(vec![
        count(&[MAKUHITA], 1, Place::Active),
        count(&[RIOLU, SOLROCK], 2, Place::Bench),
    ]);
    assert_eq!(
        named(&s, &goal, "Riolu or Solrock on the Bench, one place"),
        in_play_piece("Riolu or Solrock", 1, 2, false)
    );
}

#[test]
fn two_parts_counting_one_pokemon_each_count_it() {
    // M6b 45: the Riolu on the Bench counts for both parts, as the goal check counts them: the
    // second part has 5 of its 7 (Makuhita Active, the Riolu, three Makuhita on the Bench), and 7
    // is more than in play holds. Its piece is 2 more, not 3.
    let s = board(
        MAKUHITA,
        &[RIOLU, MAKUHITA, MAKUHITA, MAKUHITA],
        &[RIOLU],
        RIOLU,
        &[],
    );
    let basics = [RIOLU, MAKUHITA, SOLROCK];
    let goal = and(vec![
        count(&[RIOLU], 2, Place::InPlay),
        count(&basics, 7, Place::InPlay),
    ]);
    assert_eq!(
        named(&s, &goal, "2 Riolu and 7 Basic Pokémon"),
        in_play_piece("Riolu or Makuhita or Solrock", 1, 2, true)
    );
}
