//! The solver's timing on setup goals (ticket M6 15): node 0 of a new game from a real
//! decklist (`data/test-decklists.json`, never published), by your turn 1 or 2. No budget yet;
//! the figures go in the roadmap. Run with
//! `cargo test --release --test solver_setup_timing -- --ignored --nocapture`.
//! DECK (a list's key), GOAL (names, comma-separated, all of them), TURN (1 or 2), GOING
//! (first or second) and BLANK=1 (every card with a card file treated as blank) pick the run;
//! MAX caps the positions searched.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::Session;
use porytools_solver::solver::{Going, Horizon, SpeedUps, odds_going_within};

mod common;
use common::solver::in_hand_all;
use common::{cards, read};

/// A test decklist as `[print, count]`, its prints as `cards` has them.
fn test_decklist(key: &str) -> Vec<(String, u32)> {
    let lists: serde_json::Value = serde_json::from_str(&read("../data/test-decklists.json")).unwrap();
    let lines = lists["lists"][key].as_array().unwrap();
    let text: Vec<&str> = lines.iter().map(|l| l.as_str().unwrap()).collect();
    common::decklist(&text.join("\n"))
}

/// `cards` with every card that has a card file renamed, so it plays as blank.
fn blanked(cards: &Cards) -> Cards {
    let all = cards
        .iter()
        .cloned()
        .map(|mut card| {
            if porytools_solver::cards::of(&card.id).is_some() {
                card.id = format!("BLANK-{}", card.id);
                card.prints = card.prints.iter().map(|p| format!("BLANK-{p}")).collect();
            }
            card
        })
        .collect();
    Cards::new(all)
}

#[test]
#[ignore]
fn timing_of_a_setup_goal_on_a_real_deck() {
    let env = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
    let blank = std::env::var("BLANK").is_ok();
    let cards = if blank { blanked(&cards()) } else { cards() };
    let mut list = test_decklist(&env("DECK", "29678"));
    for (print, _) in &mut list {
        let card = cards
            .of_print(print)
            .or_else(|| cards.of_print(&format!("BLANK-{print}")))
            .unwrap_or_else(|| panic!("{print}"));
        *print = card.id.clone();
    }
    let names = env("GOAL", "Dreepy");
    let goal = in_hand_all(&names.split(',').collect::<Vec<_>>());
    let horizon = match env("TURN", "2").as_str() {
        "1" => Horizon::YourTurn1,
        _ => Horizon::YourTurn2,
    };
    let going = match env("GOING", "second").as_str() {
        "first" => Going::First,
        _ => Going::Second,
    };
    let max: u64 = env("MAX", "2000000000").parse().unwrap();
    let record = Session::new_game_from_your_view(&cards, list, 0).record().clone();
    if let Ok(path) = std::env::var("JOB") {
        common::solver::write_job(&path, &record, None, &goal, horizon, Some(going));
        return;
    }
    let start = Instant::now();
    let result = odds_going_within(
        &cards,
        &record,
        None,
        &goal,
        horizon,
        Some(going),
        SpeedUps::ALL,
        max,
    );
    let took = start.elapsed();
    let per_second = match &result {
        Ok((_, stats)) => stats.positions as f64 / took.as_secs_f64(),
        Err(_) => 0.0,
    };
    eprintln!(
        "{names}, {horizon:?}, {going:?}, blank {blank}: {result:?} in {took:?}, {per_second:.0} positions/s"
    );
}
