//! Goal-aware chance steps (ticket M6 23, `docs/solver.md`, "Outs and goal-aware chance
//! steps"): fewer classes where the goal and its outs can't tell cards apart, exact only. The
//! plain search is the reference: the same odds with `SpeedUps::out_classes` on and off, and
//! a smaller search with it on. Cards that look as if they can't matter but do stay apart.

use crate::cards::testing::your_turn_1_going_second;
use crate::game::Record;

use super::inert::{LUNATONE, MEOWTH_EX, PSYCHIC, SOLROCK, SWITCH, contents, play_first, run};

const GRAVITY_MOUNTAIN: &str = "SSP-177"; // Stadium, no card file
use super::*;

/// Every goal: the plain search, all speed-ups, and all but `out_classes` give the same odds.
/// How many goals had odds strictly between 0 and 1, and the positions searched with all
/// speed-ups without and with `out_classes`, summed. Sure-out groups are off: a draw they value
/// merges what `out_classes` would (a Supporter drawn while one is being played, M6a 15), so
/// they would hide what it saves.
fn same_odds(record: &Record, goals: &[Goal]) -> (usize, u64, u64) {
    let all = SpeedUps {
        sure_out_groups: false,
        ..SpeedUps::ALL
    };
    let without = SpeedUps {
        out_classes: false,
        ..all
    };
    let (mut between, mut before, mut after) = (0, 0, 0);
    for goal in goals {
        let (plain, _) = run(record, goal, SpeedUps::NONE);
        between += (plain > 0.0 && plain < 1.0) as usize;
        let (on, with_stats) = run(record, goal, all);
        let (off, without_stats) = run(record, goal, without);
        assert!(close(on, plain), "{goal:?} on: {on} vs {plain}");
        assert!(close(off, plain), "{goal:?} off: {off} vs {plain}");
        before += without_stats.positions;
        after += with_stats.positions;
    }
    (between, before, after)
}

#[test]
fn a_search_filter_no_usable_card_carries_no_longer_splits_inert_cards() {
    // Meowth ex is your Active: its Last-Ditch Catch fires only when it's benched from the
    // hand, and the deck has no other. So after Lillie's Determination nothing can search a
    // Supporter, and the Supporters drawn are one class with the Energy and blank Items.
    let deck = contents(&[
        (MEOWTH_EX, 1),
        (RIOLU, 3),
        (FIGHTING, 12),
        (LILLIES_DETERMINATION, 3),
        (BLANK_SUPPORTER, 3),
        (BOSSS_ORDERS, 2),
        (BLANK_ITEM, 5),
        (POKE_PAD, 2),
    ]);
    let hand = [
        MEOWTH_EX,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        BLANK_ITEM,
        BLANK_ITEM,
        FIGHTING,
    ];
    let prizes = [
        RIOLU,
        FIGHTING,
        FIGHTING,
        BLANK_SUPPORTER,
        BOSSS_ORDERS,
        BLANK_ITEM,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let goals = [in_hand(RIOLU, 1), in_hand(RIOLU, 2), in_hand(POKE_PAD, 1)];
    let (between, before, after) = same_odds(s.record(), &goals);
    assert_eq!(between, 3);
    assert!(
        after < before,
        "{after} positions with out classes vs {before} without"
    );
}

#[test]
fn an_ability_still_to_use_in_play_keeps_its_filter_live() {
    // Lunatone is on the Bench with Solrock Active, Lunar Cycle not used: after Lillie's
    // Determination, a Basic Fighting Energy drawn lets it draw 3 and a Psychic Energy doesn't,
    // though no card left to draw carries the filter.
    let deck = contents(&[
        (RIOLU, 3),
        (LUNATONE, 1),
        (SOLROCK, 1),
        (FIGHTING, 10),
        (PSYCHIC, 30),
        (POKE_PAD, 2),
        (LILLIES_DETERMINATION, 2),
    ]);
    let hand = [
        SOLROCK,
        LUNATONE,
        POKE_PAD,
        LILLIES_DETERMINATION,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let (between, _, _) = same_odds(s.record(), &[in_hand(RIOLU, 1)]);
    assert_eq!(between, 1);
}

#[test]
fn switch_and_a_stadium_are_inert_for_a_hand_goal_when_nothing_takes_cards_back() {
    // After Lillie's Determination, Switch only changes your Active and Gravity Mountain has no
    // effect the engine runs: for a goal in the hand, with nothing in the decklist taking cards
    // back from the discard pile, they're one class with the Energy and blank Items.
    let deck = contents(&[
        (RIOLU, 4),
        (FIGHTING, 12),
        (LILLIES_DETERMINATION, 3),
        (SWITCH, 2),
        (GRAVITY_MOUNTAIN, 2),
        (BLANK_ITEM, 3),
        (POKE_PAD, 2),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        SWITCH,
        GRAVITY_MOUNTAIN,
        FIGHTING,
    ];
    let prizes = [RIOLU, FIGHTING, SWITCH, BLANK_ITEM, FIGHTING, GRAVITY_MOUNTAIN];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let goals = [in_hand(RIOLU, 1), in_hand(RIOLU, 2)];
    let (between, before, after) = same_odds(s.record(), &goals);
    assert_eq!(between, 2);
    assert!(
        after < before,
        "{after} positions with out classes vs {before} without"
    );
}

/// After Lillie's Determination, with two of `item` in hand and more in the deck: "Riolu in
/// hand" by the plain search and all speed-ups, and the positions searched with all of them.
fn lillies_with_items(item: &str) -> (f64, f64, u64) {
    let deck = contents(&[
        (RIOLU, 4),
        (FIGHTING, 12),
        (LILLIES_DETERMINATION, 3),
        (item, 4),
        (POKE_PAD, 2),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        item,
        item,
        FIGHTING,
    ];
    let prizes = [RIOLU, FIGHTING, item, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let goal = in_hand(RIOLU, 1);
    let (plain, _) = run(s.record(), &goal, SpeedUps::NONE);
    let (on, stats) = run(s.record(), &goal, SpeedUps::ALL);
    (plain, on, stats.positions)
}

#[test]
fn an_item_that_only_changes_damage_is_harmless_and_an_unclassified_one_isnt() {
    // Harmless by what a card can do (owner, 2026-12-03): an effect on damage moves no card
    // between zones, so after Lillie's the Damage Item is one class with the Energy. The
    // Unclassified Item's effect isn't classified, so it stays a class of its own.
    let (plain, on, damage) = lillies_with_items(DAMAGE_ITEM);
    assert!(close(on, plain), "Damage Item: {on} vs {plain}");
    assert!(plain > 0.0 && plain < 1.0, "{plain}");
    let (plain, on, unclassified) = lillies_with_items(UNCLASSIFIED_ITEM);
    assert!(close(on, plain), "Unclassified Item: {on} vs {plain}");
    assert!(
        damage < unclassified,
        "{damage} positions with Damage Items vs {unclassified} with Unclassified Items"
    );
}

#[test]
fn a_search_tries_the_answers_that_take_a_goal_card_first() {
    // After a first Poké Pad found nothing, the deck is known and holds Riolu: the second Poké
    // Pad taking it reaches the goal for sure, which ends the search there (the ceiling is 1).
    // Hints try that answer before taking nothing, so the rest of the turn isn't searched.
    let deck = contents(&[
        (MAKUHITA, 2),
        (RIOLU, 2),
        (FIGHTING, 12),
        (LILLIES_DETERMINATION, 3),
        (BLANK_ITEM, 4),
        (POKE_PAD, 3),
    ]);
    let hand = [
        MAKUHITA,
        POKE_PAD,
        POKE_PAD,
        LILLIES_DETERMINATION,
        BLANK_ITEM,
        FIGHTING,
        MAKUHITA,
    ];
    let prizes = [
        RIOLU,
        FIGHTING,
        FIGHTING,
        BLANK_ITEM,
        LILLIES_DETERMINATION,
        FIGHTING,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let goal = in_hand(RIOLU, 1);
    let (plain, _) = run(s.record(), &goal, SpeedUps::NONE);
    let (odds, stats) = run(s.record(), &goal, SpeedUps::ALL);
    assert!(close(plain, 1.0) && close(odds, 1.0), "{plain}, {odds}");
    assert!(stats.positions <= 10, "{} positions", stats.positions);
}
