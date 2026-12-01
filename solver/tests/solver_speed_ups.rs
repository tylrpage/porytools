//! The search's speed-ups (ticket M6 10) give the plain search's odds on real mid-turn nodes
//! of real Live games: nodes of your turns where you have a command, each with goals for
//! cards still in your deck (or prizes, before your first deck search).

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Pause, Session};
use porytools_solver::game::{self, Record};
use porytools_solver::solver::{GoalOdds, Horizon, SolveError, SpeedUps, odds_within};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

/// Goals for cards in your deck at the node (each of up to 4 names, and each pair of them), if
/// it's a node of your turn where you have a command. Before your first deck search, the
/// cards Known in your deck and then Not seen yet.
fn goals(cards: &Cards, record: &Record, node: usize) -> Vec<Vec<String>> {
    let Ok(s) = Session::at(cards, record.clone(), Some(node), None, 1) else {
        return Vec::new();
    };
    if s.pause() != &Pause::Commands(0) {
        return Vec::new();
    }
    let Ok(known) = game::knowledge(record, Some(node), 0) else {
        return Vec::new();
    };
    let Some(own) = known.players[0].own_deck.as_ref() else {
        return Vec::new();
    };
    let mut names: Vec<String> = own
        .known_in_deck
        .iter()
        .chain(&own.not_seen_yet)
        .filter_map(|(print, _)| cards.of_print(print).map(|c| c.name.clone()))
        .collect();
    names.dedup();
    names.truncate(4);
    let mut goals: Vec<Vec<String>> = names.iter().map(|n| vec![n.clone()]).collect();
    for (i, a) in names.iter().enumerate() {
        for b in &names[i + 1..] {
            goals.push(vec![a.clone(), b.clone()]);
        }
    }
    goals
}

/// Both searches on a node and goal, when each stays within `budget` positions: they must
/// agree. The odds, and how many positions each visited.
fn compare(
    cards: &Cards,
    record: &Record,
    node: usize,
    names: &[String],
    budget: u64,
) -> Option<(f64, u64, u64)> {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let goal = in_hand_all(&names);
    let solve = |speed_ups| {
        odds_within(
            cards,
            record,
            Some(node),
            &goal,
            Horizon::ThisTurn,
            speed_ups,
            budget,
        )
    };
    let (fast, fast_stats) = solve(SpeedUps::ALL).ok()?;
    let (plain, plain_stats) = match solve(SpeedUps::NONE) {
        Err(SolveError::TooBig) => return None,
        plain => plain.unwrap(),
    };
    // The same up to rounding: a chance's outcomes by class sum their chances in another order.
    let same = match (fast, plain) {
        (GoalOdds::Odds { odds: a }, GoalOdds::Odds { odds: b }) => (a - b).abs() < 1e-9,
        (a, b) => a == b,
    };
    assert!(same, "node {node}, {names:?}: {fast:?} vs {plain:?}");
    match plain {
        GoalOdds::Odds { odds } => Some((odds, fast_stats.positions, plain_stats.positions)),
        GoalOdds::AlreadyTrue => None,
    }
}

/// Every node of the game's turns of yours (or these nodes), with each goal whose plain search stays within
/// `budget` positions. How many were compared, and how many of them had odds strictly
/// between 0 and 1.
fn compare_game(
    cards: &Cards,
    game: &str,
    nodes: Option<&[usize]>,
    budget: u64,
    print: bool,
) -> (usize, usize) {
    let record = import_log(cards, game);
    let (mut compared, mut between) = (0, 0);
    for node in 0..record.nodes.len() {
        if nodes.is_some_and(|nodes| !nodes.contains(&node)) {
            continue;
        }
        for names in goals(cards, &record, node) {
            let start = Instant::now();
            let Some((odds, fast, plain)) = compare(cards, &record, node, &names, budget) else {
                continue;
            };
            compared += 1;
            between += (odds > 0.0 && odds < 1.0) as usize;
            if print {
                eprintln!(
                    "{game} node {node}, {names:?}: {odds:.4}, {fast} positions with the speed-ups, {plain} plain, {:?}",
                    start.elapsed()
                );
            }
        }
    }
    (compared, between)
}

#[test]
fn on_real_mid_turn_nodes_the_speed_ups_give_the_plain_searchs_odds() {
    let cards = cards();
    let (compared, _) = compare_game(
        &cards,
        "mlucario-ceruledge",
        Some(&[28, 29, 46, 49, 50, 51, 52, 53]),
        2000,
        false,
    );
    assert!(compared >= 20, "{compared} compared");
}

/// More games and bigger searches, in release, printing each comparison:
/// `cargo test --release --test solver_speed_ups -- --ignored --nocapture`.
#[test]
#[ignore]
fn on_many_real_mid_turn_nodes_the_speed_ups_give_the_plain_searchs_odds() {
    let cards = cards();
    for game in [
        "mlucario-ceruledge",
        "alakazam-mlucario",
        "alakazam-dragapult",
        "alakazam-gengar",
        "alakazam-mirror",
        "alakazam-hydrapple",
    ] {
        let (compared, between) = compare_game(&cards, game, None, 20_000, true);
        eprintln!("{game}: {compared} compared, {between} strictly between 0 and 1");
    }
}
