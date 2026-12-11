//! The map of ways on real nodes (ticket M6c 07, `docs/solver.md`, "The map of ways"): on
//! every kept node of the wide run (`common::wide_run`), the goal "X is Active" for each
//! Pokémon on the player's Bench there and each Pokémon the node's kept goals name. The map
//! values every chance step it meets (no exactness refusal: no draw group it can't take, no
//! chance step it doesn't value, no engine stop) and answers within its odds' bounds, or is
//! too big for the cap (a big draw: every group is valued, and the ranking that leaves some
//! out is the range's, ADR 0011). Stale
//! games are run too: the map reads the card files as they are, and nothing here is compared
//! to the kept odds.
//!
//! Each answer's time is printed with `--nocapture`. By hand, for one game, node or name:
//! `GAME=<game> NODE=<n> NAME=<name>`.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::Session;
use porytools_solver::game::Record;
use porytools_solver::solver::map::map_answer_within;
use porytools_solver::solver::{
    CardGroup, Expand, Goal, Horizon, Place, Question, SolveError, SpeedUps, Thinning,
};

mod common;
use common::cards;
use common::solver::import_log;
use common::wide_run::{GAMES, kept};

/// The names to ask "X is Active" for at the node: the player's Benched Pokémon, then the
/// Pokémon the kept goals name, each once.
fn names(cards: &Cards, record: &Record, node: usize, goals: &[&Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    };
    if let Ok(s) = Session::at(cards, record.clone(), Some(node), None, 1) {
        let state = s.state();
        if let Some(player) = state.turn_player() {
            for pk in &state.players[player as usize].bench {
                if let Some(card) = pk
                    .stack
                    .last()
                    .and_then(|&id| state.print_of(id))
                    .and_then(|p| cards.of_print(p))
                {
                    add(&card.name);
                }
            }
        }
    }
    for goal in goals {
        for name in goal.iter() {
            if cards.named(name).iter().any(|c| c.stage.is_some()) {
                add(name);
            }
        }
    }
    out
}

/// The positions each answer may make: a draw of many cards with every group valued is too
/// big until the range (ADR 0011) ranks the groups.
const CAP: u64 = 20_000;

fn active(name: &str) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name.to_string()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    }
}

/// Some minutes: `cargo test --release --test map_real_nodes -- --ignored --nocapture`.
#[test]
#[ignore]
fn on_the_kept_real_nodes_the_map_values_every_chance_step_for_x_is_active() {
    let cards = cards();
    let kept = kept();
    let mut failures = Vec::new();
    let mut answered = 0;
    let started = Instant::now();
    let cap: u64 = std::env::var("CAP").map_or(CAP, |c| c.parse().unwrap());
    let mut too_big = 0;
    let only = |var: &str, value: &str| std::env::var(var).is_ok_and(|v| v != value);
    for game in GAMES {
        if only("GAME", game) {
            continue;
        }
        let record = import_log(&cards, game);
        let mut nodes: Vec<usize> = kept.iter().filter(|k| k.game == game).map(|k| k.node).collect();
        nodes.dedup();
        for node in nodes {
            if only("NODE", &node.to_string()) {
                continue;
            }
            let goals: Vec<&Vec<String>> = kept
                .iter()
                .filter(|k| k.game == game && k.node == node)
                .map(|k| &k.goal)
                .collect();
            for name in names(&cards, &record, node, &goals) {
                if only("NAME", &name) {
                    continue;
                }
                let goal = active(&name);
                let question = Question {
                    cards: &cards,
                    record: &record,
                    node: Some(node),
                    goal: &goal,
                    horizon: Horizon::ThisTurn,
                    going: None,
                    speed_ups: SpeedUps::ALL,
                    expand: Expand::SHOWN,
                    thinning: Thinning::All,
                };
                let at = Instant::now();
                let answer = map_answer_within(&question, cap);
                let took = at.elapsed();
                let what = format!("{game} node {node}, {name} is Active");
                match answer {
                    Ok(a) => {
                        answered += 1;
                        println!("{what}: {:.2}% in {took:.2?}", a.odds * 100.0);
                        for refusal in [
                            "a chance step the map doesn't value",
                            "the engine stopped at",
                            "outcome refused",
                        ] {
                            if a.dump.contains(refusal) {
                                failures.push(format!("{what}: {refusal}"));
                            }
                        }
                        if !(0.0..=1.0 + 1e-9).contains(&a.odds) {
                            failures.push(format!("{what}: odds {}", a.odds));
                        }
                    }
                    Err(SolveError::TooBig) => {
                        too_big += 1;
                        println!("{what}: too big in {took:.2?}");
                    }
                    Err(SolveError::NotATurn | SolveError::NotYourTurn) => {}
                    Err(e) => failures.push(format!("{what}: {e}")),
                }
            }
        }
    }
    println!(
        "{answered} answers, {too_big} too big (past {cap} positions) in {:.2?}",
        started.elapsed()
    );
    assert!(answered > 0);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
