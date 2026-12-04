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
use common::wide_run::{FINGERPRINTS, GAMES, REFERENCE, Reference, fingerprint, kept, kept_fingerprints};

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
    kept: &mut Vec<Reference>,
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
            kept.push(Reference {
                game: game.to_string(),
                node,
                goal: names.clone(),
                odds,
            });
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
        &mut Vec::new(),
    );
    assert!(compared >= 20, "{compared} compared");
}

/// The wide run's budget: each search gives up past this many positions.
const WIDE_BUDGET: u64 = 20_000;

/// The games whose card files changed since their run (`wide_run`): their kept odds may be
/// out of date, so the tests on them skip these until they're rerun.
fn stale_games(cards: &Cards) -> Vec<&'static str> {
    let kept = kept_fingerprints();
    GAMES
        .into_iter()
        .filter(|game| kept.get(*game) != Some(&fingerprint(&import_log(cards, game))))
        .collect()
}

/// Every node of the wide run's games and every goal, the plain search beside the speed-ups,
/// and rewrites their kept comparisons (`REFERENCE`) and card files' fingerprints
/// (`FINGERPRINTS`). Only the games in `GAME` (comma-separated), when set: rerun a stale game
/// this way (`print_the_stale_games`). All of them after an engine change, and at a
/// milestone's end (goals the speed-ups newly finish within the budget join the list). About
/// 30 minutes for all six, in release, printing each:
/// `GAME=mlucario-ceruledge cargo test --release --test solver_speed_ups -- --ignored --nocapture`.
#[test]
#[ignore]
fn on_many_real_mid_turn_nodes_the_speed_ups_give_the_plain_searchs_odds() {
    let cards = cards();
    let only = std::env::var("GAME").ok();
    let run: Vec<&str> = GAMES
        .into_iter()
        .filter(|g| {
            only.as_deref()
                .is_none_or(|only| only.split(',').any(|o| o.trim() == *g))
        })
        .collect();
    assert!(!run.is_empty(), "no game of the wide run in GAME={only:?}");
    let mut kept: Vec<Reference> = kept()
        .into_iter()
        .filter(|r| !run.contains(&r.game.as_str()))
        .collect();
    let mut prints = kept_fingerprints();
    for game in run {
        let (compared, between) = compare_game(&cards, game, None, WIDE_BUDGET, true, &mut kept);
        eprintln!("{game}: {compared} compared, {between} strictly between 0 and 1");
        prints.insert(game.to_string(), fingerprint(&import_log(&cards, game)));
    }
    kept.sort_by_key(|r| (GAMES.iter().position(|g| *g == r.game), r.node));
    let write = |path: &str, json: String| {
        std::fs::write(
            format!("{}/{path}", env!("CARGO_MANIFEST_DIR")),
            json + "
",
        )
        .unwrap()
    };
    write(REFERENCE, serde_json::to_string_pretty(&kept).unwrap());
    write(FINGERPRINTS, serde_json::to_string_pretty(&prints).unwrap());
    eprintln!("{} comparisons kept in {REFERENCE}", kept.len());
}

/// Prints the wide run's games that are stale (their card files changed since their run),
/// with the command that reruns them:
/// `cargo test --test solver_speed_ups stale -- --ignored --nocapture`.
#[test]
#[ignore]
fn print_the_stale_games() {
    let stale = stale_games(&cards());
    if stale.is_empty() {
        eprintln!("Every game of the wide run is current.");
    } else {
        eprintln!(
            "Stale: {}. Rerun (about 5 minutes a game):
GAME={} cargo test --release --test solver_speed_ups -- --ignored --nocapture on_many",
            stale.join(", "),
            stale.join(",")
        );
    }
}

/// The wide run's kept comparisons, with the speed-ups only: each still finishes within the
/// budget and gives the plain search's odds, with every speed-up and with each left out (the
/// flags taken from `SpeedUps` itself, so a new one is checked here at once), side by side.
/// Seconds where the full run takes half an hour; it can't see goals the speed-ups newly
/// finish (the full run adds them). Stale games are skipped.
#[test]
fn on_the_wide_runs_kept_nodes_the_speed_ups_give_the_plain_searchs_odds() {
    let kept = kept();
    assert!(kept.len() >= 800, "{} kept", kept.len());
    let stale = stale_games(&cards());
    let mut each = vec![("none left out".to_string(), SpeedUps::ALL)];
    each.extend(
        SpeedUps::each_left_out()
            .into_iter()
            .map(|(flag, s)| (format!("{flag} left out"), s)),
    );
    std::thread::scope(|scope| {
        for (which, speed_ups) in &each {
            for game in GAMES.into_iter().filter(|g| !stale.contains(g)) {
                let kept = &kept;
                scope.spawn(move || check_kept(kept, game, which, *speed_ups));
            }
        }
    });
}

fn check_kept(kept: &[Reference], game: &str, which: &str, speed_ups: SpeedUps) {
    let cards = cards();
    let record = import_log(&cards, game);
    for reference in kept.iter().filter(|r| r.game == game) {
        let names: Vec<&str> = reference.goal.iter().map(String::as_str).collect();
        let goal = in_hand_all(&names);
        let node = reference.node;
        let (fast, _) = odds_within(
            &cards,
            &record,
            Some(node),
            &goal,
            Horizon::ThisTurn,
            speed_ups,
            WIDE_BUDGET,
        )
        .unwrap_or_else(|e| panic!("{which}, {game} node {node}, {names:?}: {e:?}"));
        let GoalOdds::Odds { odds } = fast else {
            panic!("{which}, {game} node {node}, {names:?}: {fast:?}");
        };
        assert!(
            (odds - reference.odds).abs() < 1e-9,
            "{which}, {game} node {node}, {names:?}: {odds} vs the plain search's {}",
            reference.odds
        );
    }
}
