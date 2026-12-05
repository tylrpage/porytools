//! The line rules never fail on a real position: every node of your turns of every imported
//! Live game where you have a command, with goals for cards still in your deck (one copy and two of each
//! name, and pairs of names). Too big is an answer; any other error (an engine refusal of a
//! step the rules proposed, a draw group or choice the engine can't take) fails. The kept
//! nodes of `solver_missed_lines.rs` are the small ones; these reach the big ones too, where
//! the Analysis reports came from.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Pause, Session};
use porytools_solver::game::state::Phase;
use porytools_solver::game::{self, Record};
use porytools_solver::solver::{
    CardGroup, Expand, Goal, Horizon, Question, SolveError, SpeedUps, rules_attempt,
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

/// Each failure on the game's nodes within `cap` positions a goal, and how many runs there were.
fn failures(cards: &Cards, game: &str, cap: u64) -> (Vec<String>, usize) {
    let record = import_log(cards, game);
    let mut failed = Vec::new();
    let mut runs = 0;
    for node in 0..record.nodes.len() {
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
            match rules_attempt(&question, cap) {
                Ok(_) | Err(SolveError::TooBig) => {}
                Err(e) => failed.push(format!("{game} node {node} {goal:?}: {e}")),
            }
        }
    }
    (failed, runs)
}

fn check(cap: u64) {
    let cards = cards();
    let mut all = Vec::new();
    for game in GAMES {
        let start = Instant::now();
        let (failed, runs) = failures(&cards, game, cap);
        eprintln!(
            "{game}: {runs} runs, {} failed, {:?}",
            failed.len(),
            start.elapsed()
        );
        all.extend(failed);
    }
    assert!(all.is_empty(), "{} failures:\n{}", all.len(), all.join("\n"));
}

/// Within a small cap, so it stays quick: the small and middle positions. Ignored until M6a
/// 18 (`docs/tickets/m6a/18-skip-refused-lines.md`) lands; then it runs in CI.
#[test]
#[ignore = "fails until M6a 18: NotExact cases and an engine stop"]
fn on_every_real_node_the_line_rules_answer_or_are_too_big() {
    check(20_000);
}

/// Within the page's cap (`POSITION_CAP`): the big positions too. By hand, in release:
/// `cargo test --release --test solver_no_refusals -- --ignored --nocapture`.
#[test]
#[ignore = "slow: the page's cap on every node"]
fn on_every_real_node_within_the_pages_cap_the_line_rules_answer_or_are_too_big() {
    check(common::report::POSITION_CAP);
}
