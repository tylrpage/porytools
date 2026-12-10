//! The share finished (M6b 43, `docs/solver.md`, "Running it"): while a goal runs the solver
//! reports how far through it is, for the page's estimated time left. It never falls, it is 1
//! at the end, and reporting it changes neither the odds nor the positions.

use super::draw_before_shuffle::lunar_cycle_draw_4_and;
use super::line_rules::question;
use super::*;
use crate::cards::testing::BLANK_SUPPORTER;
use crate::solver::{Attempt, GoalAnswer, LineStep, reported_attempt, reported_attempt_sharing};

const PSYCHIC: &str = "MEE-5";

/// Lunar Cycle used now or kept for after the Draw 4 Supporter (two options), the Supporter's
/// draw inside each of Lunar Cycle's draw groups (nested draws), toward a Riolu in hand.
fn nested_draws() -> Session<'static> {
    lunar_cycle_draw_4_and(
        [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
        1,
        BLANK_SUPPORTER,
        &[(PSYCHIC, 6), (BLANK_SUPPORTER, 3)],
    )
}

fn odds_and_positions(attempt: Attempt) -> (f64, u64, LineStep) {
    match attempt {
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, tree, .. },
            positions,
        } => (odds, positions, tree.root),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_share_rises_through_nested_draws_and_options_and_ends_at_1() {
    let s = nested_draws();
    let record = s.record().clone();
    let goal = in_hand(RIOLU, 1);
    let q = question(&record, &goal);
    let shares = std::cell::RefCell::new(Vec::new());
    let sharing = reported_attempt_sharing(&q, u64::MAX, 1, &|share| shares.borrow_mut().push(share));
    let (odds, positions, root) = odds_and_positions(sharing);
    // The board has the options and the nested draws the test is about.
    assert!(matches!(root, LineStep::Options { .. }), "{root:?}");
    let shares = shares.into_inner();
    assert!(shares.windows(2).all(|w| w[0] < w[1]), "{shares:?}");
    assert!(shares.iter().all(|s| (0.0..=1.0).contains(s)), "{shares:?}");
    assert_eq!(shares.last(), Some(&1.0));
    // It moves through the run, not only at its end: many shares, some early ones small.
    assert!(shares.len() > 10, "{shares:?}");
    assert!(shares[0] < 0.25, "{shares:?}");
    // The same answer with the report off.
    let (plain_odds, plain_positions, _) = odds_and_positions(reported_attempt(&q, u64::MAX));
    assert_eq!((plain_odds, plain_positions), (odds, positions));
}

#[test]
fn reported_every_so_many_positions() {
    let s = nested_draws();
    let record = s.record().clone();
    let goal = in_hand(RIOLU, 1);
    let q = question(&record, &goal);
    let every_one = std::cell::Cell::new(0);
    let (_, positions, _) = odds_and_positions(reported_attempt_sharing(&q, u64::MAX, 1, &|_| {
        every_one.set(every_one.get() + 1)
    }));
    let every_ten = std::cell::Cell::new(0);
    odds_and_positions(reported_attempt_sharing(&q, u64::MAX, 10, &|_| {
        every_ten.set(every_ten.get() + 1)
    }));
    // At most one report every ten positions, and the last one at the end.
    assert!(
        every_ten.get() <= positions / 10 + 1,
        "{} of {positions}",
        every_ten.get()
    );
    assert!(every_ten.get() < every_one.get());
}
