//! A Stadium in play (ticket M6b 37, `docs/solver.md`, "A Stadium in play"): an In play part
//! naming a Stadium is a piece of its own, its way playing the Stadium card, found by the
//! getting rules like any card a way needs. It counts whoever played it. The goal's Stadium is
//! never replaced by a turning-off play. Each board is small and the rules' odds are checked
//! against the reference search's; each prints its positions.
//!
//! The cards, from their text: Festival Grounds and Nighttime Mine are Stadiums; Nighttime
//! Mine: "Attacks used by each Tera Pokémon in play (both yours and your opponent's) cost {C}
//! more."; the test-only Tera Test Pokémon, Tera Tackle {C}{C}; the test-only Heavy Test
//! Stadium, a Stadium; the test-only Card Search Item: "Search your deck for a card and put it
//! into your hand. Then, shuffle your deck."; the test-only Draw 4 Supporter: "Shuffle your
//! hand into your deck. Then, draw 4 cards."; Riolu (MEG-76) and Makuhita are Basics. Only one
//! Stadium can be played during a turn, and not one with the same name as the Stadium in play
//! (the rulebook).

use super::can_attack::{best_line, can_attack, decklist, no_way_of};
use super::in_play_counts::{and, board, checked, count};
use super::inert::{SOLROCK, contents, play_first};
use super::turning_off::{FESTIVAL_GROUNDS, NIGHTTIME_MINE, under_the_mine_with};
use super::*;
use crate::cards::testing::{
    CARD_SEARCH_ITEM, DRAW_4_SUPPORTER, HEAVY_STADIUM, Side, against, in_hand as hand_ids,
};
use crate::engine::{Command, Outcome, Session};
use crate::solver::{Attempt, GoalAnswer, NoWay, Piece, Place, rules_attempt};

use super::line_rules::question;

/// Festival Grounds in play.
fn grounds() -> Goal {
    count(&[FESTIVAL_GROUNDS], 1, Place::InPlay)
}

#[test]
fn the_stadium_in_the_hand_is_played() {
    let s = board(MAKUHITA, &[], &[FESTIVAL_GROUNDS], HARIYAMA, &[]);
    let (odds, answer) = checked(&s, &grounds(), "Festival Grounds in the hand");
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Festival Grounds"]);
}

#[test]
fn the_stadium_behind_a_search() {
    let s = board(
        MAKUHITA,
        &[],
        &[CARD_SEARCH_ITEM],
        HARIYAMA,
        &[(FESTIVAL_GROUNDS, 1)],
    );
    let (odds, answer) = checked(&s, &grounds(), "Festival Grounds behind the Card Search Item");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line.first().map(String::as_str), Some("Card Search Item"));
    assert_eq!(line.last().map(String::as_str), Some("Festival Grounds"));
}

#[test]
fn the_stadium_behind_a_draw_supporter() {
    for copies in [1, 2] {
        // Solrock Active: no Hariyama can evolve it as a thin before the shuffle.
        let s = board(
            SOLROCK,
            &[],
            &[DRAW_4_SUPPORTER],
            HARIYAMA,
            &[(FESTIVAL_GROUNDS, copies)],
        );
        let board = format!("{copies} Festival Grounds in the deck, the Draw 4 Supporter");
        let (odds, answer) = checked(&s, &grounds(), &board);
        assert!(odds > 0.0 && odds < 1.0, "{board}: {odds}");
        assert_eq!(best_line(&s, &answer)[0], "Draw 4 Supporter");
    }
}

#[test]
fn every_copy_discarded_is_0_percent_naming_the_stadium() {
    let s = board(MAKUHITA, &[], &[FESTIVAL_GROUNDS], HARIYAMA, &[]);
    let grounds_card = hand_ids(&s, FESTIVAL_GROUNDS)[0];
    let s = crate::cards::testing::with_in_discard(&s, &[grounds_card]);
    let (odds, answer) = checked(&s, &grounds(), "Festival Grounds discarded");
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Festival Grounds".into(),
            part: 0,
            piece: Piece::InPlay {
                count: 1,
                more: false
            },
        })
    );
}

#[test]
fn the_turns_stadium_play_made_is_0_percent_naming_the_stadium() {
    // Heavy Test Stadium played this turn: Festival Grounds can't follow it.
    let mut s = board(MAKUHITA, &[], &[HEAVY_STADIUM, FESTIVAL_GROUNDS], HARIYAMA, &[]);
    play_first(&mut s, HEAVY_STADIUM);
    let (odds, answer) = checked(&s, &grounds(), "a Stadium played this turn");
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer).map(|n| n.piece),
        Some(Piece::InPlay {
            count: 1,
            more: false
        })
    );
}

/// Going second: their Festival Grounds played on their turn 2; at your turn 2's commands after
/// a Poké Pad that found nothing, Solrock Active (no Hariyama evolves it as a thin), in hand
/// `hand` and Hariyama, the deck also holding `deck`.
fn their_grounds(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut opening = vec![SOLROCK, POKE_PAD];
    opening.extend_from_slice(hand);
    opening.resize(7, HARIYAMA);
    let mut list = deck.to_vec();
    super::can_attack::add(&mut list, &opening[..2 + hand.len()]);
    let mut theirs = vec![MAKUHITA, FESTIVAL_GROUNDS];
    theirs.resize(7, MAKUHITA);
    let mut s = against(
        1,
        Side {
            deck: decklist(&list),
            hand: &opening,
            bench: 0,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
        Side {
            deck: contents(&[(FESTIVAL_GROUNDS, 1), (MAKUHITA, 59)]),
            hand: &theirs,
            bench: 0,
            prizes: &[MAKUHITA; 6],
            draw: MAKUHITA,
        },
    );
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
    let card = s.state().players[1]
        .hand
        .iter()
        .copied()
        .find(|&id| s.state().print_of(id) == Some(FESTIVAL_GROUNDS))
        .unwrap();
    s.submit(Command::PlayCard { card }).unwrap();
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(prints(&[HARIYAMA]))).unwrap();
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn the_opponents_copy_in_play_counts() {
    let s = their_grounds(&[DRAW_4_SUPPORTER], &[(RIOLU, 2)]);
    let record = s.record().clone();
    let attempt = rules_attempt(&question(&record, &grounds()), u64::MAX).unwrap();
    assert!(
        matches!(
            attempt,
            Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                ..
            }
        ),
        "{attempt:?}"
    );
    // In an `and`: only Riolu is looked for.
    let goal = and(vec![grounds(), count(&[RIOLU], 1, Place::InPlay)]);
    let (odds, answer) = checked(
        &s,
        &goal,
        "their Festival Grounds and Riolu, the Draw 4 Supporter",
    );
    assert!(odds > 0.0 && odds < 1.0, "{odds}");
    assert_eq!(best_line(&s, &answer)[0], "Draw 4 Supporter");
}

#[test]
fn with_a_can_attack_part_the_goals_stadium_replaces_the_mine() {
    // Under Nighttime Mine Tera Tackle costs {C}{C}{C}, one unit short with the attachment
    // used: Festival Grounds is wanted and replaces the Mine.
    let s = under_the_mine_with(&[FESTIVAL_GROUNDS], &[]);
    let goal = and(vec![grounds(), can_attack(TERA_POKEMON, "Tera Tackle")]);
    let (odds, answer) = checked(&s, &goal, "Festival Grounds and Tera Tackle under the Mine");
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Festival Grounds"]);
}

#[test]
fn the_goals_stadium_is_never_replaced_by_a_turning_off_play() {
    // Nighttime Mine is wanted: Festival Grounds would let Tera Tackle be paid but replaces the
    // Mine, so the Energy piece has no way.
    let s = under_the_mine_with(&[FESTIVAL_GROUNDS], &[]);
    let goal = and(vec![
        count(&[NIGHTTIME_MINE], 1, Place::InPlay),
        can_attack(TERA_POKEMON, "Tera Tackle"),
    ]);
    let (odds, answer) = checked(
        &s,
        &goal,
        "Nighttime Mine and Tera Tackle, Festival Grounds in hand",
    );
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Tera Test Pokémon".into(),
            part: 1,
            piece: Piece::Energy { units: 1 },
        })
    );
}

#[test]
fn another_stadium_that_would_help_the_attack_takes_the_stadium_play_the_goal_needs() {
    // Heavy Test Stadium is wanted and behind the Draw 4 Supporter; Festival Grounds in the
    // hand would replace the Mine at once, but then Heavy Test Stadium can't be played: the
    // line draws for it, and it replaces the Mine too.
    let s = under_the_mine_with(&[FESTIVAL_GROUNDS, DRAW_4_SUPPORTER], &[(HEAVY_STADIUM, 2)]);
    let goal = and(vec![
        count(&[HEAVY_STADIUM], 1, Place::InPlay),
        can_attack(TERA_POKEMON, "Tera Tackle"),
    ]);
    let (odds, answer) = checked(
        &s,
        &goal,
        "Heavy Test Stadium and Tera Tackle, Festival Grounds and the Draw 4 Supporter in hand",
    );
    assert!(odds > 0.0 && odds < 1.0, "{odds}");
    assert_eq!(best_line(&s, &answer)[0], "Draw 4 Supporter");
}

#[test]
fn the_web_fixture_of_a_stadium_board_is_current() {
    // `solver-stadium-board.json`: the web's end to end Stadium test. Festival Grounds in the
    // hand, 100%; the one Nighttime Mine discarded, 0% naming it.
    let s = board(MAKUHITA, &[], &[FESTIVAL_GROUNDS, NIGHTTIME_MINE], HARIYAMA, &[]);
    let mine = hand_ids(&s, NIGHTTIME_MINE)[0];
    let s = crate::cards::testing::with_in_discard(&s, &[mine]);
    assert_eq!(checked(&s, &grounds(), "the web's Stadium board").0, 1.0);
    let (odds, answer) = checked(
        &s,
        &count(&[NIGHTTIME_MINE], 1, Place::InPlay),
        "the web's Stadium board, the Mine",
    );
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Nighttime Mine".into(),
            part: 0,
            piece: Piece::InPlay {
                count: 1,
                more: false
            },
        })
    );
    super::line_rules::fixture("solver-stadium-board.json", s.record().to_json());
}
