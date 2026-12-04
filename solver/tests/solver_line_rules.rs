//! The line rules on a real node of a real Live game (ticket M6a 05, `docs/solver.md`, "Line
//! rules and draw groups"): node 44 of the Lucario sample, your turn 4 after the draw, with
//! the prizes the log doesn't name counted as in the deck (owner, 2026-11-30). Its table for
//! the owner's review prints on request:
//! `cargo test --release --test solver_line_rules -- --ignored --nocapture`.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Command, Session};
use porytools_solver::game::Record;
use porytools_solver::solver::{
    Attempt, Expand, Goal, GoalAnswer, Horizon, LineStep, Question, SpeedUps, rules_attempt, rules_table,
};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

const GAME: &str = "mlucario-ceruledge";
const NODE: usize = 44;

/// The site's position cap (`POSITION_CAP` in `web/src/game/analysis.ts`): about 10 s a goal
/// on the owner's desktop. Node 44 takes 30,782 positions in 1.3 s, native and WASM alike.
const POSITION_CAP: u64 = 250_000;

fn question<'a>(cards: &'a Cards, record: &'a Record, goal: &'a Goal) -> Question<'a> {
    Question {
        cards,
        record,
        node: Some(NODE),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
    }
}

/// The name of the card a command plays or uses ("bench Meowth ex"), from the session.
fn words(s: &Session, command: &Command) -> Option<String> {
    let (verb, id) = match command {
        Command::PlayCard { card } => ("play", *card),
        Command::PlayBasic { card } => ("bench", *card),
        Command::UseAbility { pokemon } => ("use", *pokemon),
        _ => return None,
    };
    Some(format!("{verb} {}", s.card(id)?.name))
}

/// The line's commands up to its first draw, in words, and the session there.
fn line_to_the_draw<'a>(s: &Session<'a>, mut step: &'a LineStep) -> (Vec<String>, Session<'a>, &'a LineStep) {
    let mut s = s.clone();
    let mut plays = Vec::new();
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                plays.extend(words(&s, command));
                s.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                s.answer(picks).unwrap();
                step = next;
            }
            LineStep::Chance { .. } | LineStep::End { .. } => return (plays, s, step),
        }
    }
}

#[test]
fn node_44_answers_within_the_cap_with_the_owners_line() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let started = Instant::now();
    let attempt = rules_attempt(&question(&cards, &record, &goal), POSITION_CAP).unwrap();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        positions,
    } = attempt
    else {
        panic!("{attempt:?}");
    };
    eprintln!("{positions} positions in {:?}", started.elapsed());
    let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
    let (plays, at, draw) = line_to_the_draw(&s, &tree.root);
    // Bench Meowth ex and take Lillie's Determination; the harmless plays and Ultra Ball (played
    // or kept); then Lillie's.
    assert_eq!(plays.first().map(String::as_str), Some("bench Meowth ex"), "{plays:?}");
    for play in ["bench Lunatone", "play Premium Power Pro"] {
        assert!(plays.iter().any(|p| p == play), "{play}: {plays:?}");
    }
    assert_eq!(
        plays.last().map(String::as_str),
        Some("play Lillie's Determination"),
        "{plays:?}"
    );
    // Lillie's draws 8; in the groups still short, Lunar Cycle.
    let LineStep::Chance { outcomes, .. } = draw else {
        panic!("{draw:?}");
    };
    let lunar_cycle = outcomes.iter().any(|branch| {
        let mut after = at.clone();
        after.call(branch.outcome.clone()).unwrap();
        let Some(next) = &branch.next else { return false };
        let (plays, _, _) = line_to_the_draw(&after, next);
        plays.iter().any(|p| p == "use Lunatone")
    });
    assert!(lunar_cycle, "no group uses Lunar Cycle");
}

#[test]
#[ignore]
fn print_node_44s_table() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let started = Instant::now();
    let table = rules_table(&question(&cards, &record, &goal), POSITION_CAP).unwrap();
    eprintln!("Node {NODE}, \"Solrock and Riolu in hand\", this turn ({:?})\n{table}", started.elapsed());
}
