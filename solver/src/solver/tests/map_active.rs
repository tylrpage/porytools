//! The map of ways' tracer (ticket M6c 03, `docs/solver.md`, "The map of ways"): the goal "X
//! is Active" on small boards with no draw, answered 0% or 100% with its line by the map's own
//! entry point. Each board is checked three ways: the map's odds never above the reference
//! search's, never below the site's solver at any thinning level, and the dump naming the ways
//! the line used.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic; Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon."; Kieran: "Choose
//! 1: • Switch your Active Pokémon with 1 of your Benched Pokémon. • During this turn, attacks
//! used by your Pokémon do 30 more damage to your opponent's Active Pokémon ex…". A player can
//! retreat once a turn, discarding Energy attached to the Active for its Retreat Cost
//! (rulebook); switching by an effect is not the retreat.

use super::can_attack::{active, attach, benched, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::line_rules::question;
use super::*;
use crate::engine::{Command, Session};
use crate::solver::map::{MapAnswer, Stop, map_answer};
use crate::solver::{Attempt, GoalAnswer, Place, Question, Thinning, rules_attempt};

const KIERAN: &str = "PRE-113";

/// Going second, Makuhita Active, Riolu and another Makuhita on the Bench, `energy` Fighting
/// Energy attached to the Active (0 or 2: its Retreat Cost paid), this turn's attachment used
/// when there are 2. `hand` is in the hand too, with Hariyama.
fn board(energy: u32, hand: &[&'static str]) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 2), (RIOLU, 1), (FIGHTING, 2), (SWITCH, 1), (KIERAN, 1)];
    list.retain(|(p, _)| ![SWITCH, KIERAN].contains(p) || hand.contains(p));
    let mut opening = vec![MAKUHITA, RIOLU, MAKUHITA, FIGHTING];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 2, &[HARIYAMA; 6], FIGHTING);
    if energy == 2 {
        let pk = active(&s);
        attach(&mut s, FIGHTING, pk);
        next_turn(&mut s, HARIYAMA);
        attach(&mut s, FIGHTING, pk);
    }
    s
}

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

pub(super) fn map_at(s: &Session, goal: &Goal, thinning: Thinning) -> MapAnswer {
    let record = s.record();
    map_answer(&Question {
        thinning,
        ..question(record, goal)
    })
    .unwrap()
}

/// The site's solver's odds, 1 for a goal already true.
fn site_odds(s: &Session, goal: &Goal, thinning: Thinning) -> f64 {
    let record = s.record();
    let q = Question {
        thinning,
        ..question(record, goal)
    };
    match rules_attempt(&q, u64::MAX).unwrap() {
        Attempt::Answer {
            answer: GoalAnswer::AlreadyTrue,
            ..
        } => 1.0,
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            ..
        } => odds,
        other => panic!("{other:?}"),
    }
}

/// The map's answer, after the three checks: at each thinning level, run to the end, the floor
/// and the ceiling meet, never above the reference search and never below the site's solver;
/// and the dump naming each way of the line.
pub(super) fn checked(s: &Session, goal: &Goal) -> MapAnswer {
    let record = s.record();
    let node = record.main_line_end();
    let answer = map_at(s, goal, Thinning::All);
    // `MAP_DUMP=1` prints each board's dump.
    if std::env::var_os("MAP_DUMP").is_some() {
        eprintln!("{}", answer.dump);
    }
    let reference = if answer.already_true {
        1.0
    } else {
        odds_at(record, node, goal)
    };
    for thinning in [Thinning::All, Thinning::NoSearches, Thinning::None] {
        let at = map_at(s, goal, thinning);
        assert_eq!(at, answer, "{thinning:?}");
        let site = site_odds(s, goal, thinning);
        if std::env::var_os("MAP_DUMP").is_some() {
            eprintln!(
                "odds: map {}, reference {reference}, site {site} at {thinning:?}",
                at.floor
            );
        }
        // Run to the end, the floor and the ceiling meet, at the reference's odds or below.
        assert_eq!(at.stop, Stop::Explored, "{}", at.dump);
        assert!(
            (at.ceiling - at.floor).abs() < 1e-12,
            "floor {} vs ceiling {}\n{}",
            at.floor,
            at.ceiling,
            at.dump
        );
        assert!(at.left_out.is_empty());
        assert!(
            at.floor <= reference + 1e-9,
            "{} by the map vs {reference} by the reference",
            at.floor
        );
        assert!(
            at.floor + 1e-9 >= site,
            "{} by the map vs {site} by the site's solver at {thinning:?}",
            at.floor
        );
    }
    for play in &answer.line {
        assert!(
            answer.dump.contains(&play.way),
            "{} not in the dump:\n{}",
            play.way,
            answer.dump
        );
    }
    answer
}

pub(super) fn ways(answer: &MapAnswer) -> Vec<&str> {
    answer.line.iter().map(|p| p.way.as_str()).collect()
}

/// The line played out from the board, a chance step by the outcome the line names: the goal
/// holds at its end.
pub(super) fn played(s: &Session<'static>, answer: &MapAnswer) -> Session<'static> {
    let mut at = s.clone();
    for play in &answer.line {
        for m in &play.moves {
            match m {
                crate::solver::Move::Command { command } => at.submit(command.clone()).unwrap(),
                crate::solver::Move::Choice { picks } => at.answer(picks).unwrap(),
                crate::solver::Move::Chance { outcome } => at.call(outcome.clone()).unwrap(),
            }
        }
    }
    at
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

#[test]
fn with_the_retreat_cost_paid_the_retreat_makes_riolu_active() {
    let s = board(2, &[]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn with_switch_in_the_hand_switch_makes_riolu_active() {
    let s = board(0, &[SWITCH]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(riolu_is_active(&played(&s, &answer)));
    // The retreat is proposed: the turn's attachment is a way to its cost, but one Energy of
    // a Retreat Cost of 2 leaves it short, so its line is dropped.
    assert!(answer.dump.contains("retreat → p0"), "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains("attach an Energy: short, its piece's other ways follow"),
        "{}",
        answer.dump
    );
    assert!(answer.dump.contains("by w0: no play: dropped"), "{}", answer.dump);
}

#[test]
fn with_kieran_in_the_hand_its_switch_mode_makes_riolu_active() {
    let s = board(0, &[KIERAN]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Kieran, mode 1"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn with_the_retreat_used_and_no_switch_there_is_no_way_and_the_piece_is_named() {
    let mut s = board(2, &[]);
    let other = benched(&s, 1);
    s.submit(Command::Retreat { to: other }).unwrap();
    while let crate::engine::Pause::Choice(c) = s.pause().clone() {
        let picks: Vec<_> = c.options.iter().take(c.min as usize).cloned().collect();
        s.answer(&picks).unwrap();
    }
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.line, []);
    assert_eq!(answer.no_way.as_deref(), Some("Riolu in the Active Spot"));
    assert!(answer.dump.contains("dead for the turn"), "{}", answer.dump);
}

#[test]
fn with_x_already_active_it_is_100_percent_with_no_play() {
    let s = board(2, &[SWITCH]);
    let answer = checked(&s, &in_play(MAKUHITA, Place::Active));
    assert!(answer.already_true);
    assert_eq!(answer.floor, 1.0);
    assert_eq!(answer.line, []);
}

/// The dump for the Switch board, against the snapshot beside this file. `MAP_SNAPSHOT=write`
/// rewrites it.
#[test]
fn the_dump_of_the_switch_board_matches_its_snapshot() {
    let s = board(0, &[SWITCH]);
    let dump = map_at(&s, &riolu_active(), Thinning::All).dump;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/solver/tests/map_active_switch.txt"
    );
    if std::env::var("MAP_SNAPSHOT").as_deref() == Ok("write") {
        std::fs::write(path, &dump).unwrap();
    }
    let snapshot = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert_eq!(dump, snapshot, "the dump:\n{dump}");
}
