//! The search split across workers (ticket M6 16) on real mid-turn nodes of a real Live game:
//! the subproblems, each solved on its own, combine into exactly the odds and line tree of
//! one search. And the timing of many workers beside one (`--ignored`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Mutex};
use std::time::{Duration, Instant};

use porytools_solver::card_data::Cards;
use porytools_solver::engine::Session;
use porytools_solver::game::Record;
use porytools_solver::solver::{
    Combined, Expand, Goal, GoalAnswer, Going, Horizon, Leaf, LeafAnswer, Question, SolveError, SpeedUps,
    Split, combine, line_tree_going_with, solve_in_order, solve_leaf, split,
};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

const GAME: &str = "mlucario-ceruledge";

/// Your turns' nodes with a command, before and after your first deck search (as in
/// `solver_line_tree`), and in your last turn after its Energy attachment (node 148: the
/// turn's start, node 147, takes minutes since Fighting Gong and Lunar Cycle have card files;
/// M6 26).
const NODES: [(usize, &[&str]); 6] = [
    (28, &["Solrock", "Riolu"]),
    (28, &["Lunatone", "Riolu"]),
    (29, &["Solrock", "Riolu"]),
    (44, &["Mega Lucario ex", "Riolu"]),
    (148, &["Mega Lucario ex"]),
    (148, &["Riolu"]),
];

fn question<'a>(cards: &'a Cards, record: &'a Record, node: usize, goal: &'a Goal) -> Question<'a> {
    Question {
        cards,
        record,
        node: Some(node),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        sampling: None,
    }
}

fn whole(q: &Question) -> Result<GoalAnswer, SolveError> {
    line_tree_going_with(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        q.expand,
    )
    .map(|(a, _)| a)
}

/// A subproblem's answer through JSON, as a worker sends it.
fn solved(q: &Question, leaf: &Leaf) -> Result<LeafAnswer, SolveError> {
    let answer = solve_leaf(q, leaf, u64::MAX)?;
    Ok(serde_json::from_str(&serde_json::to_string(&answer).unwrap()).unwrap())
}

/// The subproblems solved on `workers` threads (none: on this one), as the page's workers
/// do: each takes the next one still needed, and after an answer sure to reach the goal asks
/// `combine` which are still needed; then combined. With how many subproblems, the time of
/// the longest, and the time of the whole run (each thread's card data loaded before, as a
/// worker's is).
fn split_up(
    q: &Question,
    target: usize,
    workers: usize,
) -> (Result<GoalAnswer, SolveError>, usize, Duration, Duration) {
    let start = Instant::now();
    let (depth, leaves) = match split(q, target).unwrap() {
        Split::AlreadyTrue => return (Ok(GoalAnswer::AlreadyTrue), 0, Duration::ZERO, start.elapsed()),
        Split::Leaves { depth, leaves } => (depth, leaves),
    };
    if workers == 0 {
        let answer = solve_in_order(q, depth, &leaves, |leaf| solved(q, leaf)).map(|(a, _, _)| a);
        return (answer, leaves.len(), Duration::ZERO, start.elapsed());
    }
    let planned = start.elapsed();
    let next = AtomicUsize::new(0);
    let answers: Mutex<Vec<Option<LeafAnswer>>> = Mutex::new(vec![None; leaves.len()]);
    let needed = Mutex::new(vec![true; leaves.len()]);
    let longest = Mutex::new(Duration::ZERO);
    let ready = Barrier::new(workers + 1);
    let (record, node, goal, horizon) = (q.record, q.node, q.goal, q.horizon);
    let (going, speed_ups, expand, sampling) = (q.going, q.speed_ups, q.expand, q.sampling);
    let solving = std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                // Card data isn't shared between threads: each loads its own.
                let cards = cards();
                let q = Question {
                    cards: &cards,
                    record,
                    node,
                    goal,
                    horizon,
                    going,
                    speed_ups,
                    expand,
                    sampling,
                };
                ready.wait();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(leaf) = leaves.get(i) else { break };
                    if !needed.lock().unwrap()[i] {
                        continue;
                    }
                    let took = Instant::now();
                    let answer = solved(&q, leaf).unwrap();
                    let took = took.elapsed();
                    let mut longest = longest.lock().unwrap();
                    *longest = (*longest).max(took);
                    drop(longest);
                    let sure = matches!(answer, LeafAnswer::Solved { odds, .. } if odds == 1.0);
                    answers.lock().unwrap()[i] = Some(answer);
                    if sure {
                        let so_far = answers.lock().unwrap().clone();
                        if let (Combined::Needs { leaves: still }, _) =
                            combine(&q, depth, &leaves, &so_far).unwrap()
                        {
                            let mut needed = needed.lock().unwrap();
                            needed.fill(false);
                            for j in still {
                                needed[j as usize] = true;
                            }
                        } else {
                            needed.lock().unwrap().fill(false);
                        }
                    }
                }
            });
        }
        ready.wait();
        Instant::now()
    })
    .elapsed();
    // What's left (subproblems the combined walk only reaches once others are answered), on
    // this thread.
    let combining = Instant::now();
    let mut answers = answers.into_inner().unwrap();
    let answer = loop {
        match combine(q, depth, &leaves, &answers) {
            Ok((Combined::Answer { answer }, _)) => break Ok(answer),
            Ok((Combined::Needs { leaves: still }, _)) => {
                for j in still {
                    answers[j as usize] = Some(solved(q, &leaves[j as usize]).unwrap());
                }
            }
            Err(e) => break Err(e),
        }
    };
    let took = planned + solving + combining.elapsed();
    (answer, leaves.len(), longest.into_inner().unwrap(), took)
}

#[test]
fn on_real_mid_turn_nodes_many_workers_give_one_searchs_odds_and_tree() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let mut split_into = Vec::new();
    for (node, names) in NODES {
        let goal = in_hand_all(names);
        let q = question(&cards, &record, node, &goal);
        let one = whole(&q).unwrap();
        for target in [1, 8, 64] {
            let (many, leaves, _, _) = split_up(&q, target, 0);
            eprintln!(
                "node {node} target {target}: {leaves} same {}",
                many.as_ref().ok() == Some(&one)
            );
            assert_eq!(many.unwrap(), one, "node {node}, {names:?}, {leaves} subproblems");
            split_into.push(leaves);
        }
    }
    assert!(
        split_into.iter().filter(|&&n| n >= 8).count() >= 4,
        "subproblems: {split_into:?}"
    );
}

/// Run with `cargo test --release --test solver_split -- --ignored --nocapture`. NODE and GOAL
/// (names, comma-separated, all of them) pick the node and goal; WORKERS the threads (default
/// 8); TARGET the subproblems asked for (default 8 a worker); SETUP a setup goal instead.
#[test]
#[ignore]
fn timing_of_many_workers_beside_one() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let node: usize = std::env::var("NODE")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(28);
    let names = std::env::var("GOAL").unwrap_or("Solrock,Riolu".into());
    let goal = in_hand_all(&names.split(',').collect::<Vec<_>>());
    let workers: usize = std::env::var("WORKERS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(8);
    let target: usize = std::env::var("TARGET")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(8 * workers);
    // SETUP=n: instead, from node 0 of a new game from a 60-card deck with Lillie's
    // Determination, Hariyama in hand by your turn n, going second.
    let setup = std::env::var("SETUP").ok().and_then(|n| n.parse::<u32>().ok());
    let lillies: Vec<(String, u32)> = [
        ("MEG-72", 4),
        ("MEG-73", 3),
        ("MEG-119", 4),
        ("MEG-76", 4),
        ("MEE-14", 45),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let new_game = Session::new_game_from_your_view(&cards, lillies, 0)
        .record()
        .clone();
    let hariyama = in_hand_all(&["Hariyama"]);
    let (q, names) = match setup {
        Some(n) => (
            Question {
                node: None,
                horizon: if n == 1 {
                    Horizon::YourTurn1
                } else {
                    Horizon::YourTurn2
                },
                going: Some(Going::Second),
                ..question(&cards, &new_game, 0, &hariyama)
            },
            format!("setup by your turn {n}, Hariyama"),
        ),
        None => (
            question(&cards, &record, node, &goal),
            format!("node {node}, {names}"),
        ),
    };
    let start = Instant::now();
    let one = whole(&q);
    let alone = start.elapsed();
    for n in [1, workers] {
        let (many, leaves, longest, took) = split_up(&q, target, n);
        assert_eq!(many, one);
        eprintln!(
            "{names}: one search {alone:?}; split into {leaves}, {n} workers: {took:?} (longest subproblem {longest:?})"
        );
    }
}
