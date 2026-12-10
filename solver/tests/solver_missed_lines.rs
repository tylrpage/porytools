//! The missed-lines list on real nodes (ticket M6a 08, `docs/solver.md`, "Missed lines"): the
//! line rules on every kept comparison of the wide run (`common::wide_run`), against the
//! plain search's kept odds. Above is a failure (it breaks soundness); below is a missed line,
//! listed in `tests/fixtures/missed-lines.json` for the owner's review. No reference search
//! runs here. Stale games (`print_the_stale_games` in `solver_speed_ups.rs`) are skipped, and
//! their listed entries kept as they are until the game is rerun.
//!
//! The same nodes, of stale games too, are run against the positions baseline
//! (`solver::positions`): it needs no reference search.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::solver::missed_lines::{self, MissedLine, Source};
use porytools_solver::solver::positions::{self, Positions};
use porytools_solver::solver::{
    Attempt, Expand, GoalAnswer, Horizon, Question, SpeedUps, Thinning, rules_attempt,
};

mod common;
use common::cards;
use common::report::TEST_CAP;
use common::solver::{import_log, in_hand_all};
use common::wide_run::{GAMES, fingerprint, kept, kept_fingerprints};

#[test]
fn on_the_kept_real_nodes_the_line_rules_are_never_above_and_each_one_below_is_a_listed_missed_line() {
    let cards = cards();
    let prints = kept_fingerprints();
    let kept = kept();
    let mut current = Vec::new();
    let mut found = Vec::new();
    let mut failures = Vec::new();
    for game in GAMES {
        let record = import_log(&cards, game);
        if prints.get(game) != Some(&fingerprint(&record)) {
            continue;
        }
        current.push(game);
        for k in kept.iter().filter(|k| k.game == game) {
            let names: Vec<&str> = k.goal.iter().map(String::as_str).collect();
            let goal = in_hand_all(&names);
            let question = Question {
                cards: &cards,
                record: &record,
                node: Some(k.node),
                goal: &goal,
                horizon: Horizon::ThisTurn,
                going: None,
                speed_ups: SpeedUps::ALL,
                expand: Expand::SHOWN,
                thinning: Thinning::All,
            };
            let odds = match rules_attempt(&question, TEST_CAP) {
                Ok(Attempt::Answer {
                    answer: GoalAnswer::Odds { odds, .. },
                    ..
                }) => odds,
                other => {
                    failures.push(format!("{game} node {} {names:?}: {other:?}", k.node));
                    continue;
                }
            };
            if odds > k.odds + 1e-9 {
                failures.push(format!(
                    "{game} node {} {names:?}: {odds} above the kept {}",
                    k.node, k.odds
                ));
            } else if odds < k.odds - 1e-9 {
                found.push(MissedLine {
                    source: Source::RealNode {
                        game: game.to_string(),
                        node: k.node,
                    },
                    goal: k.goal.clone(),
                    or: false,
                    solver_odds: odds,
                    reference_odds: Some(k.odds),
                    better_line: None,
                    state: Default::default(),
                    note: None,
                });
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), missed_lines::PATH);
    let owns = |m: &MissedLine| {
        !m.or && matches!(&m.source, Source::RealNode { game, .. } if current.contains(&game.as_str()))
    };
    missed_lines::check_file(&path, owns, &found);
}

/// The line rules' runs on the kept nodes `wanted` picks, of every game of the wide run, stale
/// ones too, each within the tests' cap (`TEST_CAP`, the page's until M6b 47). The nodes are independent, so they run on every core,
/// handed out one at a time, each thread with its own `Cards` (its cache isn't shared between
/// threads); the result keeps the kept nodes' order.
fn runs_on_the_kept_nodes(wanted: impl Fn(&Source, &[String]) -> bool) -> Vec<Positions> {
    let cards = cards();
    let kept = kept();
    let records: Vec<_> = GAMES
        .iter()
        .map(|game| (*game, import_log(&cards, game)))
        .collect();
    let mut jobs = Vec::new();
    for (game, record) in &records {
        for k in kept.iter().filter(|k| k.game == *game) {
            let source = Source::RealNode {
                game: game.to_string(),
                node: k.node,
            };
            if wanted(&source, &k.goal) {
                jobs.push((*game, record, k, source));
            }
        }
    }
    let run = |cards: &Cards, i: usize| {
        let (game, record, k, source) = &jobs[i];
        let names: Vec<&str> = k.goal.iter().map(String::as_str).collect();
        let goal = in_hand_all(&names);
        let question = Question {
            cards,
            record,
            node: Some(k.node),
            goal: &goal,
            horizon: Horizon::ThisTurn,
            going: None,
            speed_ups: SpeedUps::ALL,
            expand: Expand::SHOWN,
            thinning: Thinning::All,
        };
        match rules_attempt(&question, TEST_CAP) {
            Ok(Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                positions,
            }) => Positions::answered(source.clone(), k.goal.clone(), positions, odds),
            Ok(Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                positions,
            }) => Positions::answered(source.clone(), k.goal.clone(), positions, 1.0),
            other => {
                println!("no answer: {game} node {} {names:?}: {other:?}", k.node);
                Positions::unanswered(source.clone(), k.goal.clone())
            }
        }
    };
    let next = AtomicUsize::new(0);
    let visited = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()) {
            scope.spawn(|| {
                let cards = common::cards();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs.len() {
                        break;
                    }
                    let started = Instant::now();
                    let positions = run(&cards, i);
                    visited.lock().unwrap().push((i, positions, started.elapsed()));
                }
            });
        }
    });
    let mut visited = visited.into_inner().unwrap();
    // The slowest nodes: they set how long the run takes, whatever the number of cores.
    visited.sort_by_key(|(_, _, took)| std::cmp::Reverse(*took));
    for (i, positions, took) in visited
        .iter()
        .take(10)
        .filter(|(_, _, took)| took.as_secs() >= 10)
    {
        let (game, _, k, _) = &jobs[*i];
        println!(
            "slow: {:.0} s, {game} node {} {:?}: {:?} positions",
            took.as_secs_f64(),
            k.node,
            k.goal,
            positions.positions
        );
    }
    visited.sort_by_key(|(i, _, _)| *i);
    visited.into_iter().map(|(_, positions, _)| positions).collect()
}

/// The default run takes the kept nodes that answered within this many positions at the
/// baseline (most of them, a few seconds in all); the rest wait for the run by hand.
const QUICK: u64 = 5_000;

#[test]
fn no_small_kept_real_node_answers_worse_than_at_the_positions_baseline() {
    // The line rules' odds are never below the baseline's, and a node that answered there
    // still answers within the tests' cap. Recording is the full run's (below).
    if positions::recording() {
        return;
    }
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), positions::PATH);
    let quick: Vec<Positions> = positions::load(&path)
        .into_iter()
        .filter(|p| matches!(p.source, Source::RealNode { .. }))
        .filter(|p| p.positions.is_some_and(|n| n <= QUICK))
        .collect();
    assert!(!quick.is_empty(), "no baseline for the real nodes at {path}");
    let is_quick =
        |source: &Source, goal: &[String]| quick.iter().any(|p| p.source == *source && p.goal == goal);
    let visited = runs_on_the_kept_nodes(is_quick);
    positions::check_file(&path, |p| is_quick(&p.source, &p.goal), &visited);
}

#[test]
#[ignore = "slow (under a minute on 20 cores since M6b 39): every kept real node within the tests' cap; run it at the end of each step of the one model's build"]
fn no_kept_real_node_answers_worse_than_at_the_positions_baseline() {
    // `cargo test --test solver_missed_lines -- --ignored --nocapture`; with
    // `PORYTOOLS_REWRITE_POSITIONS=1` it records the real nodes' baseline again.
    let visited = runs_on_the_kept_nodes(|_, _| true);
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), positions::PATH);
    positions::check_file(&path, |p| matches!(p.source, Source::RealNode { .. }), &visited);
}
