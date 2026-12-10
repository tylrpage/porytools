//! The report's solver section (ticket M6a 23, `docs/solver.md`, "The report's solver
//! section"): an answer carries each draw's groups and the source of each, and a failed run
//! carries the harmless stack where its error was raised and, for `NotExact`, the card and
//! the draw. Expected values from the card text and the closed forms.

use super::draw_before_shuffle::lunar_cycle_draw_4_and;
use super::harmless_limits::ultra_ball_discards_the_energy;
use super::line_rules::{lillies_the_only_way, question};
use super::*;
use crate::cards::testing::{BLANK_SUPPORTER, ENERGY_DRAW_2_POKEMON};
use crate::engine::Outcome;
use crate::solver::{
    Attempt, ChanceStep, DrawReport, GoalAnswer, GroupSource, LineRule, Question, SolverReport,
    reported_attempt,
};

const FIGHTING_GONG: &str = "ASC-187";
const PSYCHIC: &str = "MEE-5";

fn reported(s: &Session, goal: &Goal) -> Attempt {
    let record = s.record().clone();
    reported_attempt(&question(&record, goal), u64::MAX)
}

fn solver_of(attempt: Attempt) -> (f64, SolverReport) {
    match attempt {
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, solver, .. },
            ..
        } => (odds, solver),
        other => panic!("{other:?}"),
    }
}

fn rules_of(source: &GroupSource) -> &[LineRule] {
    match source {
        GroupSource::Line { rules } => rules,
        other => panic!("{other:?}"),
    }
}

/// Whether a group's example hand holds one of `prints`.
fn drew(example: &Outcome, prints: &[&str]) -> bool {
    matches!(example, Outcome::Cards(cards) if cards.iter().any(|c| prints.contains(&c.as_str())))
}

#[test]
fn an_answer_carries_each_draws_groups_and_the_source_of_each() {
    // "Riolu in hand", Lillie's Determination the only way: it shuffles the 4 Energy in and
    // draws 8 of 50: 2 Riolu, 2 searches that find Riolu (Poké Pad, Fighting Gong), 46 others.
    let s = lillies_the_only_way();
    let (odds, solver) = solver_of(reported(&s, &in_hand(RIOLU, 1)));
    assert!(
        solver.harmless.is_empty() && solver.not_exact.is_none(),
        "{solver:?}"
    );
    let [draw] = &solver.draws[..] else {
        panic!("one draw: {:?}", solver.draws);
    };
    assert_eq!(draw.card, "Lillie's Determination");
    assert_eq!(draw.kind, ChanceStep::Draw);
    assert_eq!(draw.line, ["play Lillie's Determination"]);
    // No earlier draw; the Energy can't help, so it's counted as harmless.
    assert!(draw.stack.is_empty(), "{:?}", draw.stack);
    assert!(draw.harmless.iter().any(|p| p == PSYCHIC), "{:?}", draw.harmless);
    assert!(!draw.harmless.iter().any(|p| p == RIOLU), "{:?}", draw.harmless);

    // Every group, before the tree shows some as one: chances sum to 1 and value the odds.
    let total: f64 = draw.groups.iter().map(|g| g.chance).sum();
    assert!(close(total, 1.0), "{total}");
    let valued: f64 = draw.groups.iter().map(|g| g.chance * g.odds).sum();
    assert!(close(valued, odds), "{valued} vs {odds}");

    // Nothing that helps: C(46,8)/C(50,8), no rule proposes a play.
    let none = draw
        .groups
        .iter()
        .find(|g| g.cards.is_empty())
        .expect("a no-out group");
    let closed_form = (42.0 * 41.0 * 40.0 * 39.0) / (50.0 * 49.0 * 48.0 * 47.0);
    assert!(
        close(none.chance, closed_form),
        "{} vs {closed_form}",
        none.chance
    );
    assert_eq!(none.odds, 0.0);
    assert_eq!(rules_of(&none.source), [LineRule::NoPlay]);

    // A Riolu drawn: the goal holds (rule 1), counted apart by the Riolu.
    let riolu = draw
        .groups
        .iter()
        .find(|g| drew(&g.example, &[RIOLU]))
        .expect("a group with a Riolu");
    assert_eq!(riolu.odds, 1.0);
    assert!(
        riolu.cards.iter().any(|c| c.prints.iter().any(|p| p == RIOLU)),
        "{riolu:?}"
    );
    assert_eq!(rules_of(&riolu.source), [LineRule::GoalHolds]);

    // A search drawn and no Riolu: rule 2's line alone reaches the goal for sure, so it's
    // taken.
    let search = draw
        .groups
        .iter()
        .find(|g| drew(&g.example, &[POKE_PAD, FIGHTING_GONG]) && !drew(&g.example, &[RIOLU]))
        .expect("a group with a search and no Riolu");
    assert_eq!(search.odds, 1.0);
    assert_eq!(rules_of(&search.source), [LineRule::SearchesLine]);
}

#[test]
fn a_draw_inside_a_group_has_the_earlier_draws_harmless_cards_on_its_stack() {
    // Lunar Cycle used before the Draw 4 Supporter (`draw_before_shuffle.rs`): the Supporter's
    // draw comes inside a group of Lunar Cycle's, so its stack holds what Lunar Cycle's draw
    // counted as harmless, and its line passes through that group.
    let s = lunar_cycle_draw_4_and(
        [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
        1,
        BLANK_SUPPORTER,
        &[(PSYCHIC, 6), (BLANK_SUPPORTER, 3)],
    );
    let (_, solver) = solver_of(reported(&s, &in_hand(RIOLU, 1)));
    assert!(!solver.draws.is_empty());
    // Each draw is inside as many draws as its line has draw groups, each of them a stack entry.
    for draw in &solver.draws {
        let groups = draw.line.iter().filter(|step| step.contains("'s draw: ")).count();
        assert_eq!(draw.stack.len(), groups, "{draw:?}");
    }
    // Lunar Cycle used now: the Supporter's draw inside one of its groups has what that group
    // counts together first on its stack.
    let lunar_cycle = solver
        .draws
        .iter()
        .find(|d| d.card == "Lunatone" && d.stack.is_empty())
        .expect("Lunar Cycle's draw used first");
    let inner: Vec<&DrawReport> = solver
        .draws
        .iter()
        .filter(|d| d.line.iter().any(|step| step.starts_with("Lunatone's draw: ")))
        .collect();
    assert!(
        !inner.is_empty(),
        "a draw inside Lunar Cycle's groups: {:?}",
        solver.draws
    );
    // Each group's own entry (M6a 24): Lunar Cycle's harmless cards, less a playable class
    // the group drew below its limit (counted exactly there).
    for draw in inner {
        assert!(!draw.stack[0].is_empty(), "{draw:?}");
        assert!(
            draw.stack[0].iter().all(|p| lunar_cycle.harmless.contains(p)),
            "{draw:?} vs {:?}",
            lunar_cycle.harmless
        );
    }
}

#[test]
fn a_not_exact_error_carries_the_card_the_draw_and_the_harmless_stack() {
    // The trace's board (`trace.rs`): Lunar Cycle's draw counts Psychic Energy at its limit
    // with the harmless cards, and Draw 2 Pokémon's draw inside it, after Ultra Ball's cost
    // discarded them, counts it apart.
    let s = ultra_ball_discards_the_energy();
    let Attempt::Failed { message, solver } = reported(&s, &in_hand(BLANK_ITEM, 4)) else {
        panic!("not failed");
    };
    let not_exact = solver.not_exact.expect("NotExact's card and draw");
    assert_eq!(not_exact.card, "Basic Psychic Energy");
    assert_eq!(not_exact.draw, "Draw 2 Pokémon");
    assert!(message.contains("Basic Psychic Energy"), "{message}");
    // Raised inside Lunar Cycle's draw, which counted Psychic Energy with the harmless cards.
    let [earlier] = &solver.harmless[..] else {
        panic!("one earlier draw: {:?}", solver.harmless);
    };
    assert!(earlier.iter().any(|p| p == PSYCHIC), "{earlier:?}");
    assert!(solver.draws.is_empty());
}

#[test]
fn a_goal_the_line_rules_dont_answer_yet_is_not_answered_yet() {
    // Next turn isn't covered yet: the page says "Not available yet" (M6b 12).
    let s = lillies_the_only_way();
    let record = s.record().clone();
    let goal = in_hand(RIOLU, 1);
    let q = Question {
        horizon: Horizon::NextTurn,
        ..question(&record, &goal)
    };
    assert_eq!(reported_attempt(&q, u64::MAX), Attempt::NotAnsweredYet);
}

#[test]
fn an_error_before_the_line_rules_carries_an_empty_section() {
    // A node the record doesn't have: no line, no draw, no stack.
    let s = lillies_the_only_way();
    let record = s.record().clone();
    let goal = in_hand(RIOLU, 1);
    let q = Question {
        node: Some(record.nodes.len() + 5),
        ..question(&record, &goal)
    };
    let Attempt::Failed { message: _, solver } = reported_attempt(&q, u64::MAX) else {
        panic!("not failed");
    };
    assert_eq!(solver, SolverReport::default());
}

#[test]
fn a_draw_below_a_playable_limit_counts_it_exactly_so_a_later_draw_may_count_it_apart() {
    // The Lunar Cycle board with 2 Psychic Energy and Energy Draw 2 Pokémon in the deck (the
    // trace's board before M6a 24): Energy Draw 2's draw before the shuffle tracks the Psychic
    // Energy, which Lunar Cycle's draw counted up to its limit of 1. In a group that drew none,
    // every hand has none, so it answers; never above the reference search (below it is a
    // missed line: Energy Draw 2's own line, not this ticket's).
    let s = lunar_cycle_draw_4_and(
        [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
        1,
        BLANK_SUPPORTER,
        &[
            (FIGHTING, 3),
            (PSYCHIC, 2),
            (BLANK_SUPPORTER, 3),
            (ENERGY_DRAW_2_POKEMON, 1),
        ],
    );
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let (odds, _) = solver_of(reported(&s, &goal));
        let reference = super::draw_before_shuffle::reference(&s, &goal);
        assert!(
            odds <= reference + 1e-9,
            "{goal:?}: {odds} above the reference's {reference}"
        );
        assert!(odds > 0.0, "{goal:?}");
    }
}

#[test]
fn a_can_attack_answer_carries_its_draws_groups_with_no_code_of_the_pieces_own() {
    // Mega Brave with Switch only in the deck (`draws_on_pieces.rs`): the Energy goes onto
    // Mega Lucario ex, then the Draw 4 Supporter draws 4 of the deck and the Hariyama shuffled
    // back, looking for Switch. The report's solver section is the In hand one's.
    use super::draws_on_pieces::{c, deck_size, mega_brave, switch_needed};
    const SWITCH: &str = super::inert::SWITCH;
    let s = switch_needed(&[FIGHTING], &[(SWITCH, 1), (PSYCHIC, 6)]);
    let n = deck_size(&s) + 2;
    let expected = 1.0 - c(n - 1, 4) / c(n, 4);
    let (odds, solver) = solver_of(reported(&s, &mega_brave()));
    assert!(close(odds, expected), "{odds} vs {expected}");
    let [draw] = &solver.draws[..] else {
        panic!("one draw: {:?}", solver.draws);
    };
    assert_eq!(draw.card, "Draw 4 Supporter");
    assert_eq!(draw.kind, ChanceStep::Draw);
    assert_eq!(
        draw.line.last().map(String::as_str),
        Some("play Draw 4 Supporter")
    );
    assert!(draw.stack.is_empty(), "{:?}", draw.stack);
    assert!(draw.harmless.iter().any(|p| p == PSYCHIC), "{:?}", draw.harmless);
    assert!(!draw.harmless.iter().any(|p| p == SWITCH), "{:?}", draw.harmless);
    let total: f64 = draw.groups.iter().map(|g| g.chance).sum();
    assert!(close(total, 1.0), "{total}");
    let valued: f64 = draw.groups.iter().map(|g| g.chance * g.odds).sum();
    assert!(close(valued, odds), "{valued} vs {odds}");
    // Switch drawn: the board rule switches Mega Lucario ex in, and the goal holds.
    let switch = draw
        .groups
        .iter()
        .find(|g| drew(&g.example, &[SWITCH]))
        .expect("a group with Switch");
    assert_eq!(switch.odds, 1.0);
    assert_eq!(
        rules_of(&switch.source),
        [LineRule::BoardPlay, LineRule::GoalHolds]
    );
}
