//! Too big names the draw (M6b 42, `docs/solver.md`, "Running it"): a Too big answer names the
//! widest draw the line rules built (whose, how many cards, how many groups) and how many draws
//! they worked out, and a draw with more groups than the position cap has left is Too big before
//! any of its groups is played. Neither changes an answer within the cap.

use super::line_rules::question;
use super::the_rest::{DEVOLVE, RECYCLE, lillies_with_effect_cards};
use super::*;
use crate::solver::{Attempt, GoalAnswer, TooBigReport, WidestDraw, reported_attempt};

/// Lillie's Determination's draw of 8 of 50 is the only play, toward 2 Riolu, 2 Recycle and 2
/// Devolve in hand (2 Riolu, 4 of each Item in the deck).
fn wide_draw() -> (Session<'static>, Goal) {
    let s = lillies_with_effect_cards(&[]);
    let goal = Goal::And {
        parts: vec![in_hand(RIOLU, 2), in_hand(RECYCLE, 2), in_hand(DEVOLVE, 2)],
    };
    (s, goal)
}

/// The answer within `cap`: the odds, the positions and Lillie's groups; or Too big's report.
fn run(s: &Session, goal: &Goal, cap: u64) -> Result<(f64, u64, usize), TooBigReport> {
    let record = s.record().clone();
    match reported_attempt(&question(&record, goal), cap) {
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, solver, .. },
            positions,
        } => {
            let [draw] = &solver.draws[..] else {
                panic!("one draw: {:?}", solver.draws);
            };
            assert_eq!(draw.card, "Lillie's Determination");
            Ok((odds, positions, draw.groups.len()))
        }
        Attempt::TooBig { solver } => Err(solver.too_big.expect("a Too big report")),
        other => panic!("{other:?}"),
    }
}

/// The draw's groups: each count of Riolu (0 to 2) and of each Item (0 to 4) that fits in 8
/// cards, 71 count vectors, less the 5 merged into the one group that covers the goal (2 Riolu
/// with 2 to 4 of each Item, at most 8 cards: 6 vectors).
const GROUPS: u64 = 66;

#[test]
fn a_draw_wider_than_the_positions_left_is_too_big_at_once_and_named() {
    let (s, goal) = wide_draw();
    let (_, positions, groups) = run(&s, &goal, u64::MAX).unwrap();
    assert!(positions > GROUPS, "{positions}");
    assert_eq!(groups as u64, GROUPS);
    let cap = GROUPS - 1;
    let report = run(&s, &goal, cap).unwrap_err();
    assert_eq!(
        report.widest,
        Some(WidestDraw {
            card: "Lillie's Determination".into(),
            drawn: 8,
            groups: GROUPS,
        })
    );
    assert_eq!(report.draws, 0);
    // Stopped at the draw, before its groups: no position past the ones before it.
    assert!(report.positions < cap, "{}", report.positions);
}

#[test]
fn a_cap_that_fits_answers_as_before() {
    let (s, goal) = wide_draw();
    let (odds, positions, groups) = run(&s, &goal, u64::MAX).unwrap();
    assert_eq!(run(&s, &goal, positions).unwrap(), (odds, positions, groups));
    // One position short, Too big once the groups are being played: the draw is the widest.
    let report = run(&s, &goal, positions - 1).unwrap_err();
    assert_eq!(report.draws, 1);
    assert_eq!(report.widest.unwrap().groups, GROUPS);
}
