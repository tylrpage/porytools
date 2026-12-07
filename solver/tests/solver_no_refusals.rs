//! The line rules never fail on a real position: every node of your turns of every imported
//! Live game where you have a command, with goals for cards still in your deck (one copy and two of each
//! name, and pairs of names). Too big is an answer; any other error, and any skipped line (an
//! engine refusal of a step the rules proposed, a draw group or choice the engine can't take:
//! ADR 0007), fails, unless it is listed in `KNOWN`. The kept nodes of `solver_missed_lines.rs`
//! are the small ones; these reach the big ones too, where the Analysis reports came from.
//!
//! By hand, for one game or node, or another cap: `GAME=<game> NODE=<n> CAP=<positions>`.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Pause, Session};
use porytools_solver::game::state::Phase;
use porytools_solver::game::{self, Record};
use porytools_solver::solver::{
    Attempt, CardGroup, Expand, Goal, GoalAnswer, Horizon, Question, SolveError, SpeedUps, rules_attempt,
};

mod common;
use common::cards;
use common::solver::import_log;

/// Every imported Live game under `tests/fixtures/live/`.
const GAMES: [&str; 24] = [
    "alakazam-dragapult-2",
    "alakazam-dragapult",
    "alakazam-gengar",
    "alakazam-hydrapple",
    "alakazam-igglybuff",
    "alakazam-mabomasnow",
    "alakazam-mgolisopod",
    "alakazam-mirror",
    "alakazam-mkangaskhan",
    "alakazam-mlucario-2",
    "alakazam-mlucario",
    "alakazam-mrayquaza-2",
    "alakazam-mrayquaza-3",
    "alakazam-mrayquaza",
    "alakazam-ogerpon-meganium",
    "alakazam-ogerpon-venusaur",
    "alakazam-ragingbolt",
    "alakazam-talonflame",
    "flead-nszoro",
    "mlucario-ceruledge",
    "ptcgl-game",
    "q-board-opponent",
    "q-board-you",
    "q-dialogs",
];

fn in_hand(name: &str, at_least: u32) -> Goal {
    Goal::InHand {
        cards: CardGroup {
            names: vec![name.to_string()],
            prints: Vec::new(),
        },
        at_least,
    }
}

/// Goals for up to 4 names still in your deck at the node, if it's a node of your turn where
/// you have a command (past the setup): each name once and twice, and each pair once.
fn goals(cards: &Cards, record: &Record, node: usize) -> Vec<Goal> {
    let Ok(s) = Session::at(cards, record.clone(), Some(node), None, 1) else {
        return Vec::new();
    };
    if s.pause() != &Pause::Commands(0) || s.state().phase != Phase::Play {
        return Vec::new();
    }
    let Ok(known) = game::knowledge(record, Some(node), 0) else {
        return Vec::new();
    };
    let Some(own) = known.players[0].own_deck.as_ref() else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for (print, _) in own.known_in_deck.iter().chain(&own.not_seen_yet) {
        if let Some(card) = cards.of_print(print)
            && !names.contains(&card.name)
        {
            names.push(card.name.clone());
        }
    }
    names.truncate(4);
    let mut goals = Vec::new();
    for (i, a) in names.iter().enumerate() {
        goals.push(in_hand(a, 1));
        goals.push(in_hand(a, 2));
        for b in &names[i + 1..] {
            goals.push(Goal::And {
                parts: vec![in_hand(a, 1), in_hand(b, 1)],
            });
        }
    }
    goals
}

/// Known failures within the CI cap (M6a 18): the game, the node, and words of the message.
/// Each is a missing case to fix, not an accepted outcome; a fixed one must leave the list.
const KNOWN: [(&str, usize, &str); 3] = [
    // A search reaching into an empty unknown deck (the deck's last cards are known top or
    // bottom cards): an engine stop, skipped as a refusal.
    ("alakazam-gengar", 158, "deck pool is empty"),
    // Missing exactness cases (`SolveError::NotExact`): a later draw counts apart cards an
    // earlier one counted together as harmless.
    ("mlucario-ceruledge", 24, "draw counts Hariyama apart"),
    ("q-dialogs", 18, "Lillie's Determination's draw counts"),
];

/// Whether a failure (`failures`) is one of `KNOWN`.
fn known(failure: &str, (game, node, words): (&str, usize, &str)) -> bool {
    failure.starts_with(&format!("{game} node {node} ")) && failure.contains(words)
}

/// Each failure on the game's nodes within `cap` positions a goal, and how many runs there were.
fn failures(cards: &Cards, game: &str, cap: u64) -> (Vec<String>, usize) {
    let record = import_log(cards, game);
    let mut failed = Vec::new();
    let mut runs = 0;
    let only: Option<usize> = std::env::var("NODE").ok().and_then(|n| n.parse().ok());
    for node in 0..record.nodes.len() {
        if only.is_some_and(|n| n != node) {
            continue;
        }
        for goal in goals(cards, &record, node) {
            runs += 1;
            let question = Question {
                cards,
                record: &record,
                node: Some(node),
                goal: &goal,
                horizon: Horizon::ThisTurn,
                going: None,
                speed_ups: SpeedUps::ALL,
                expand: Expand::SHOWN,
            };
            let start = Instant::now();
            let attempt = rules_attempt(&question, cap);
            if start.elapsed().as_secs_f64() > 1.0 {
                eprintln!("  slow: node {node} {goal:?}: {:?}", start.elapsed());
            }
            match attempt {
                Ok(Attempt::Answer {
                    answer: GoalAnswer::Odds { skipped, .. },
                    ..
                }) if !skipped.is_empty() => {
                    failed.push(format!("{game} node {node} {goal:?}: skipped {skipped:?}"))
                }
                Ok(_) | Err(SolveError::TooBig) => {}
                Err(e) => failed.push(format!("{game} node {node} {goal:?}: {e}")),
            }
        }
    }
    (failed, runs)
}

/// Runs the sweep within `cap` and fails on any failure not in `KNOWN`; with `stale`, also on
/// a known one that no longer fails (only within the CI cap, where the list is kept).
fn check(cap: u64, stale: bool) {
    let cap = std::env::var("CAP")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(cap);
    let only = std::env::var("GAME").ok();
    let by_hand = only.is_some() || std::env::var("NODE").is_ok();
    let cards = cards();
    let mut all = Vec::new();
    for game in GAMES {
        if only.as_deref().is_some_and(|g| g != game) {
            continue;
        }
        let start = Instant::now();
        let (failed, runs) = failures(&cards, game, cap);
        eprintln!(
            "{game}: {runs} runs, {} failed, {:?}",
            failed.len(),
            start.elapsed()
        );
        all.extend(failed);
    }
    let new: Vec<&String> = all
        .iter()
        .filter(|f| !KNOWN.iter().any(|&k| known(f, k)))
        .collect();
    let gone: Vec<_> = KNOWN
        .iter()
        .filter(|&&k| !all.iter().any(|f| known(f, k)))
        .collect();
    let new_list: Vec<&str> = new.iter().map(|f| f.as_str()).collect();
    assert!(
        new.is_empty(),
        "{} failures:
{}",
        new.len(),
        new_list.join(
            "
"
        )
    );
    if stale && !by_hand {
        assert!(
            gone.is_empty(),
            "known failures gone, take them off KNOWN: {gone:?}"
        );
    }
}

/// Within a small cap, so it stays quick (about 3 minutes in the test profile): the small and
/// middle positions. Runs in CI (M6a 18).
#[test]
fn on_every_real_node_the_line_rules_answer_or_are_too_big() {
    check(5_000, true);
}

/// Within the page's cap (`POSITION_CAP`): the big positions too. By hand, in release:
/// `cargo test --release --test solver_no_refusals -- --ignored --nocapture`.
#[test]
#[ignore = "slow: the page's cap on every node"]
fn on_every_real_node_within_the_pages_cap_the_line_rules_answer_or_are_too_big() {
    check(common::report::POSITION_CAP, false);
}
