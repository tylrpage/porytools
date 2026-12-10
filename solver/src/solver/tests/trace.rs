//! The solver trace (ticket M6a 22, `docs/solver.md`, "Tracing a line"), with the `trace`
//! feature on: `cargo test --features trace`.

use super::harmless_limits::ultra_ball_discards_the_energy;
use super::inert::MEOWTH_EX;
use super::line_rules::{question, ultra_ball_to_play};
use super::*;
use crate::engine::Pick;
use crate::solver::rules::{Step, options_line};
use crate::solver::trace::capture;
use crate::solver::{SolveError, rules_attempt};

/// The trace's lines that contain every one of `words`.
fn lines_with<'t>(text: &'t str, words: &[&str]) -> Vec<&'t str> {
    text.lines()
        .filter(|l| words.iter().all(|w| l.contains(w)))
        .collect()
}

#[test]
fn a_draw_that_splits_an_earlier_draws_harmless_card_is_traced_with_the_line_so_far() {
    // Lunar Cycle's draw counts Psychic Energy at its limit with the harmless cards; Ultra
    // Ball's cost then discards both Psychic Energy, and Draw 2 Pokémon's draw before the
    // shuffle counts it apart: `NotExact` (`harmless_limits.rs`).
    let s = ultra_ball_discards_the_energy();
    let goal = in_hand(BLANK_ITEM, 4);
    let record = s.record().clone();
    let (result, text) = capture(|| rules_attempt(&question(&record, &goal), u64::MAX));
    let Err(SolveError::NotExact { card, .. }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(card, "Basic Psychic Energy");

    // Each draw: its harmless stack, then its groups, harmless cards and what it splits.
    assert!(
        !lines_with(&text, &["draw (", "harmless stack empty"]).is_empty(),
        "the first draw has no earlier draw:
{text}"
    );
    assert!(
        !lines_with(
            &text,
            &["draw (", "harmless stack [", "Basic Psychic Energy (MEE-5)"]
        )
        .is_empty(),
        "a later draw's stack holds Psychic Energy:
{text}"
    );
    assert!(
        !lines_with(&text, &["draw (", "groups, harmless [", "splits nothing"]).is_empty(),
        "{text}"
    );
    // The groups, named by their outs, with their chances.
    assert!(
        !lines_with(&text, &["group 1 [Blank Item (TEST-1)]: chance "]).is_empty(),
        "{text}"
    );
    assert!(
        !lines_with(&text, &["group no outs: chance "]).is_empty(),
        "{text}"
    );
    // The split card, where the error is raised, with the line that led there.
    assert!(
        !lines_with(&text, &["draw (", "splits [Basic Psychic Energy (MEE-5)]"]).is_empty(),
        "{text}"
    );
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.contains("NotExact:") && l.contains("Basic Psychic Energy"))
        .unwrap_or_else(|| {
            panic!(
                "no NotExact line:
{text}"
            )
        });
    let line_so_far = lines[at + 1];
    assert!(line_so_far.contains("line so far:"), "{line_so_far}");
    for step in [
        "Lunatone: use its Ability",
        "Ultra Ball: its discard",
        "Draw 2 Pokémon: bench it",
        "Draw 2 Pokémon: use its Ability",
    ] {
        assert!(line_so_far.contains(step), "{step} missing from {line_so_far}");
    }
    assert!(
        line_so_far.find("Lunatone").unwrap() < line_so_far.find("Draw 2 Pokémon: use").unwrap(),
        "in the order played: {line_so_far}"
    );
}

#[test]
fn a_refused_step_and_its_skip_are_traced_where_raised() {
    // Ultra Ball's discard answered with no card: the engine refuses it, and the option is
    // skipped for the other (`line_rules.rs`, "a refused option is skipped").
    let (s, ball, psychic) = ultra_ball_to_play();
    let record = s.record().clone();
    let goal = in_hand(MEOWTH_EX, 1);
    let options = vec![
        Step::Choice(Vec::new()),
        Step::Choice(psychic[..2].iter().map(|&id| Pick::Card(id)).collect()),
    ];
    let ((line, _), text) = capture(|| options_line(&question(&record, &goal), ball, "Ultra Ball", options));
    assert_eq!(line.unwrap().odds(), 1.0);
    let lines: Vec<&str> = text.lines().collect();
    for raised in [
        "refused: Ultra Ball, its discard",
        "skipped (the line is dropped): Ultra Ball, its discard",
    ] {
        let at = lines
            .iter()
            .position(|l| l.contains(raised))
            .unwrap_or_else(|| panic!("no {raised:?}:\n{text}"));
        assert!(lines[at + 1].contains("line so far:"), "{text}");
    }
}

#[test]
fn the_trace_only_goes_to_the_capture_while_capturing() {
    let ((), inner) = capture(|| {
        let ((), nested) = capture(|| crate::solver::trace::emit("inside".into(), false));
        assert!(nested.contains("inside"));
        crate::solver::trace::emit("outside".into(), false);
    });
    assert!(inner.contains("outside") && !inner.contains("inside"), "{inner}");
}

#[test]
fn a_drawing_ability_rule_5_leaves_out_is_traced_with_why() {
    // The Lunar Cycle board with no Supporter, "Riolu and Basic Fighting Energy in hand": Lunar
    // Cycle's cost would discard the one Basic Fighting Energy, which the goal counts, so rule 5
    // leaves it out (M6b 38).
    let s = super::drawing_abilities::lunar_cycle_and_no_supporter();
    let goal = Goal::And {
        parts: vec![in_hand(RIOLU, 1), in_hand(FIGHTING, 1)],
    };
    let record = s.record().clone();
    let (result, text) = capture(|| rules_attempt(&question(&record, &goal), u64::MAX));
    assert!(result.is_ok(), "{result:?}");
    assert!(
        !lines_with(
            &text,
            &[
                "rule 5 leaves out MEG-74's Ability",
                "its cost can't be paid from spare cards"
            ]
        )
        .is_empty(),
        "{text}"
    );
}
