//! Setup goals (ticket M6 15): from node 0 of a new game from a decklist, by your turn 1 or 2,
//! going first or second, against the passive opponent. The opening hand and the mulligan
//! redraws are chances. Expected values come from the closed form the odds page uses: a
//! shuffled deck is in random order, so the opening hand, the prizes and the draws are
//! disjoint random slices of it, and a mulligan redraws until the hand has a Basic Pokémon,
//! so only hands with one count, each in proportion. Both players draw on their first turn.

use super::*;
use crate::engine::Session;
use crate::solver::{GoalAnswer, Going, LineStep, SolveError, line_tree_going, odds_going_with};

const LILLIES_DETERMINATION: &str = "MEG-119"; // Supporter: shuffle your hand in, draw 6 (8 with 6 prizes)

fn new_game(deck: &[(&str, u32)]) -> Record {
    let list: Contents = deck.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    Session::new_game_from_your_view(cards(), list, 7)
        .record()
        .clone()
}

fn setup_odds(record: &Record, goal: &Goal, horizon: Horizon, going: Going, speed_ups: SpeedUps) -> f64 {
    let (answer, _) = odds_going_with(cards(), record, None, goal, horizon, Some(going), speed_ups).unwrap();
    number(answer)
}

/// The setup odds from the plain search, after checking that the speed-ups give the same.
fn node_0_odds(record: &Record, goal: &Goal, horizon: Horizon, going: Going) -> f64 {
    let plain = setup_odds(record, goal, horizon, going, SpeedUps::NONE);
    let fast = setup_odds(record, goal, horizon, going, SpeedUps::ALL);
    assert!(
        close(fast, plain),
        "{goal:?}: {fast} with the speed-ups vs {plain}"
    );
    plain
}

/// The odds page's closed form for one goal card: P(at least one of `goal` copies among the
/// opening 7 and the next `draws` cards | the 7 have one of `basics`), in a deck of `size`.
fn closed_form(size: u32, basics: u32, goal: u32, draws: u32) -> f64 {
    let others = size - basics - goal;
    let (mut hit, mut valid) = (0.0, 0.0);
    for b in 1..=basics.min(7) {
        for g in 0..=goal.min(7 - b) {
            let o = 7 - b - g;
            let ways = choose(basics, b) * choose(goal, g) * choose(others, o) / choose(size, 7);
            valid += ways;
            // The draws are a random slice of the 13 − … cards after the hand.
            let rest = size - 7;
            let missed = choose(rest - (goal - g), draws) / choose(rest, draws);
            hit += ways * if g > 0 { 1.0 } else { 1.0 - missed };
        }
    }
    hit / valid
}

// Makuhita is the only Basic; Hariyama (Stage 1) is the goal. A quarter of opening hands
// (C(17,7)/C(20,7)) have no Makuhita and are mulligans.
const SMALL_DECK: [(&str, u32); 3] = [(MAKUHITA, 3), (HARIYAMA, 2), (FIGHTING, 15)];

#[test]
fn by_your_turn_1_counts_the_opening_hand_after_mulligans_and_the_first_draw() {
    let record = new_game(&SMALL_DECK);
    let goal = in_hand(HARIYAMA, 1);
    let expected = closed_form(20, 3, 2, 1);
    for going in [Going::First, Going::Second] {
        let odds = node_0_odds(&record, &goal, Horizon::YourTurn1, going);
        assert!(close(odds, expected), "{going:?}: {odds} vs {expected}");
    }
}

#[test]
fn by_your_turn_2_counts_two_draws_going_first_or_second() {
    let record = new_game(&SMALL_DECK);
    let goal = in_hand(HARIYAMA, 1);
    let expected = closed_form(20, 3, 2, 2);
    for going in [Going::First, Going::Second] {
        let odds = node_0_odds(&record, &goal, Horizon::YourTurn2, going);
        assert!(close(odds, expected), "{going:?}: {odds} vs {expected}");
    }
}

#[test]
fn going_second_can_play_a_draw_supporter_on_turn_1_and_going_first_cannot() {
    // One Lillie's Determination: going second, a hand with it (and a Makuhita to start)
    // shuffles in and draws 8, so more hands find Hariyama by your turn 1. Going first, no
    // Supporter on turn 1: the odds page's number.
    let deck = [
        (MAKUHITA, 3),
        (HARIYAMA, 2),
        (LILLIES_DETERMINATION, 1),
        (FIGHTING, 14),
    ];
    let record = new_game(&deck);
    let goal = in_hand(HARIYAMA, 1);
    let first = node_0_odds(&record, &goal, Horizon::YourTurn1, Going::First);
    let second = node_0_odds(&record, &goal, Horizon::YourTurn1, Going::Second);
    let expected = closed_form(20, 3, 2, 1);
    assert!(close(first, expected), "{first} vs {expected}");
    assert!(second > first + 0.01, "{second} vs {first}");
}

const POKE_PAD_POR: &str = "POR-81"; // searches a Pokémon without a Rule Box
const CRUSHING_HAMMER: &str = "POR-71"; // an Item with no card file: blank
const UNFAIR_STAMP: &str = "TWM-165"; // another Item with no card file

#[test]
fn alike_cards_from_the_setup_give_the_plain_searchs_odds() {
    // Blank Items are alike from the opening hand on (nothing can go into the
    // deck), and Poké Pad is a first search part way through a turn.
    let deck = [
        (MAKUHITA, 3),
        (HARIYAMA, 2),
        (POKE_PAD_POR, 1),
        (CRUSHING_HAMMER, 1),
        (UNFAIR_STAMP, 1),
        (FIGHTING, 12),
    ];
    let record = new_game(&deck);
    let goal = in_hand(HARIYAMA, 1);
    // Poké Pad finds Hariyama: better than the odds page's number.
    let odds = node_0_odds(&record, &goal, Horizon::YourTurn1, Going::First);
    assert!(odds > closed_form(20, 3, 2, 1) + 0.01, "{odds}");
}

#[test]
fn irrelevant_cards_give_the_plain_searchs_odds_for_a_goal_of_two_groups() {
    // Every card blank: the cards the goal doesn't name are alike by kind (Basic Pokémon or
    // not). Riolu is a second Basic; the goal is Hariyama or four Fighting Energy.
    let deck = [
        (MAKUHITA, 2),
        (RIOLU, 2),
        (HARIYAMA, 2),
        (CRUSHING_HAMMER, 2),
        (FIGHTING, 12),
    ];
    let record = new_game(&deck);
    let goal = Goal::Or {
        parts: vec![in_hand(HARIYAMA, 1), in_hand(FIGHTING, 4)],
    };
    for going in [Going::First, Going::Second] {
        node_0_odds(&record, &goal, Horizon::YourTurn1, going);
    }
}

#[test]
fn a_setup_goal_needs_going_first_or_second_at_node_0() {
    let record = new_game(&SMALL_DECK);
    let goal = in_hand(HARIYAMA, 1);
    let answer = odds_going_with(
        cards(),
        &record,
        None,
        &goal,
        Horizon::YourTurn1,
        None,
        SpeedUps::ALL,
    );
    assert_eq!(answer.unwrap_err(), SolveError::GoingFirstOrSecond);
}

#[test]
fn a_deck_with_no_basic_pokemon_has_no_setup_odds() {
    let record = new_game(&[(HARIYAMA, 2), (FIGHTING, 18)]);
    let goal = in_hand(HARIYAMA, 1);
    let answer = odds_going_with(
        cards(),
        &record,
        None,
        &goal,
        Horizon::YourTurn1,
        Some(Going::First),
        SpeedUps::ALL,
    );
    assert_eq!(answer.unwrap_err(), SolveError::NoBasicPokemon);
}

#[test]
fn a_setup_goal_has_a_line_tree_from_the_opening_hand_with_only_hands_that_have_a_basic() {
    let record = new_game(&SMALL_DECK);
    let goal = in_hand(HARIYAMA, 1);
    let answer = line_tree_going(
        cards(),
        &record,
        None,
        &goal,
        Horizon::YourTurn1,
        Some(Going::Second),
    )
    .unwrap();
    let GoalAnswer::Odds { odds, tree, .. } = answer else {
        panic!("already true");
    };
    assert!(close(odds, closed_form(20, 3, 2, 1)), "{odds}");
    // The tree starts at the opening hand: its chances, mulligans averaged out, sum to 1.
    let LineStep::Chance {
        outcomes,
        others,
        no_way,
        ..
    } = &tree.root
    else {
        panic!("{:?}", tree.root);
    };
    let total: f64 = outcomes.iter().map(|o| o.chance).sum::<f64>()
        + others.as_ref().map_or(0.0, |o| o.chance)
        + no_way.as_ref().map_or(0.0, |o| o.chance);
    assert!(close(total, 1.0), "{total}");
}

#[test]
fn in_the_setup_which_basic_goes_active_first_matters_to_the_speed_ups_too() {
    // With no Active yet, the first Basic played is the Active: benching two Basics doesn't
    // commute there, so order pruning must try both orders.
    let record = new_game(&[(RIOLU, 3), (MAKUHITA, 3), (FIGHTING, 14)]);
    for active in [RIOLU, MAKUHITA] {
        let goal = Goal::InPlay {
            cards: CardGroup {
                names: vec![name(active)],
                prints: Vec::new(),
            },
            at_least: 1,
            place: crate::solver::Place::Active,
        };
        let odds = node_0_odds(&record, &goal, Horizon::YourTurn1, Going::First);
        assert!(odds > 0.5, "{active}: {odds}");
    }
}
