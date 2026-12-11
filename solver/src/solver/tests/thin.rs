//! The rules before a big draw (ticket M6 33, `docs/solver.md`, "Sure-out groups and the
//! rules before a draw"): thin before the shuffle, and more draws dominate. The small boards'
//! kept odds are the reference: the same odds with each rule on and off, and a smaller search
//! with it on; the test-only kit shows what keeps a rule off.

use super::small_boards::{board, rule_test, search};
use super::*;

/// All speed-ups but thinning before the shuffle.
const WITHOUT_THIN: SpeedUps = SpeedUps {
    thin_before_shuffle: false,
    ..SpeedUps::ALL
};

#[test]
fn a_harmless_item_is_played_before_lillies_rather_than_shuffled_in() {
    // Two Damage Items (only damage: harmless here) and a Fighting Energy in hand, with
    // Lillie's Determination: playing them first is at least as good as shuffling them in
    // (the coupling in the spec), so Lillie's waits until they're played.
    rule_test("Damage Items before Lillie's", &["Makuhita"], WITHOUT_THIN);
    rule_test(
        "Damage Items before Lillie's",
        &["Riolu", "Makuhita"],
        WITHOUT_THIN,
    );
}

#[test]
fn a_card_that_reads_the_hands_size_keeps_thinning_before_the_shuffle_off() {
    // The kit board has a Supporter that draws until 6 in the deck list: keeping a card in the
    // hand changes what it draws, so playing the harmless Damage Item first may not be as good.
    let b = board("kit cards");
    for goal in b.goals {
        let (_, on) = search(b, goal, SpeedUps::ALL);
        let (_, off) = search(b, goal, WITHOUT_THIN);
        assert_eq!(on.positions, off.positions, "{goal:?}");
    }
}

/// All speed-ups but more draws dominating.
const WITHOUT_MORE_DRAWS: SpeedUps = SpeedUps {
    more_draws: false,
    ..SpeedUps::ALL
};

#[test]
fn lillies_is_played_rather_than_a_supporter_that_draws_fewer() {
    // Lillie's Determination draws 8 (6 prizes left), the Draw 4 Supporter 4, both after
    // shuffling the hand in: the 4 are the first 4 of the 8, and more cards never lower an
    // "at least" goal, so playing the Draw 4 Supporter isn't tried.
    rule_test("Lillie's or Draw 4 in hand", &["Makuhita"], WITHOUT_MORE_DRAWS);
}

#[test]
fn meowth_ex_takes_lillies_rather_than_a_supporter_that_draws_fewer() {
    // Meowth ex's Last-Ditch Catch searches for a Supporter: taking the Draw 4 Supporter
    // isn't tried while Lillie's can be taken (the one left behind is a dead card in the deck
    // either way once the turn's Supporter is played).
    rule_test(
        "Meowth ex picks Lillie's or Draw 4",
        &["Makuhita"],
        WITHOUT_MORE_DRAWS,
    );
}

#[test]
fn a_tool_or_stadium_that_changes_only_costs_plays_to_no_effect_unless_cards_come_back() {
    // Air Balloon (a cheaper retreat) and Nighttime Mine (dearer Tera attacks) change only
    // costs: for a goal in the hand their play changes nothing, until something can take the
    // Energy a retreat discards back (Night Stretcher ASC-196, from the discard pile).
    use crate::solver::thin::Thin;
    const AIR_BALLOON: &str = "ASC-181";
    const NIGHTTIME_MINE: &str = "ASC-197";
    const NIGHT_STRETCHER: &str = "ASC-196";
    let goal = in_hand(RIOLU, 1);
    let def = |print: &str| crate::cards::of(&cards().of_print(print).unwrap().id);
    let list = |extra: &str| -> Contents {
        vec![
            (AIR_BALLOON.into(), 2),
            (NIGHTTIME_MINE.into(), 2),
            (extra.into(), 4),
            (FIGHTING.into(), 52),
        ]
    };
    let thin = Thin::new(
        cards(),
        &crate::solver::pieces::Needs::of(&goal),
        Some(&list(RIOLU)),
    )
    .unwrap();
    assert!(thin.plays_to_no_effect(def(AIR_BALLOON)));
    assert!(thin.plays_to_no_effect(def(NIGHTTIME_MINE)));
    let thin = Thin::new(
        cards(),
        &crate::solver::pieces::Needs::of(&goal),
        Some(&list(NIGHT_STRETCHER)),
    )
    .unwrap();
    assert!(!thin.plays_to_no_effect(def(AIR_BALLOON)));
    assert!(!thin.plays_to_no_effect(def(NIGHTTIME_MINE)));
}
