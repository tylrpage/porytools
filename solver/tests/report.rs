//! Reproduces an Analysis report (`.claude/skills/analysis-report/SKILL.md`): runs the job
//! file `web/scripts/repro/repro.ts` wrote, as the page did, and prints what the report said
//! and the line tree now. Run by hand, never in CI:
//!
//! `REPORT=<job.json> cargo test --release --test report -- --ignored --nocapture`

mod common;
use common::report::{Report, dump};
use porytools_solver::solver::{Attempt, GoalAnswer};

#[test]
#[ignore = "run by hand on a report's job file"]
fn reproduce_a_report() {
    let path = std::env::var("REPORT").expect("set REPORT to the job file's path");
    let report = Report::load(&path);
    let said = &report.said;
    println!("Report: {} ({})", said.goal_text, said.turn);
    match (&said.error, &said.answer) {
        (Some(error), _) => println!("Then:   error: {error}"),
        (None, Some(answer)) => println!("Then:   odds {} via {:?}", answer.odds, answer.line),
        (None, None) => println!("Then:   too big for now"),
    }
    if !said.feedback.is_empty() {
        println!("Player: {}", said.feedback);
    }
    match report.attempt() {
        Err(e) => println!("Now:    error: {e}"),
        Ok(Attempt::Answer {
            answer:
                GoalAnswer::Odds {
                    odds,
                    tree,
                    outs,
                    not_considered,
                },
            positions,
        }) => {
            println!("Now:    odds {odds} ({positions} positions)");
            let outs: Vec<String> = outs
                .outs
                .iter()
                .map(|o| format!("{}{}", o.print, if o.supported { "" } else { " (unsupported)" }))
                .collect();
            println!("Outs:   {}", outs.join(", "));
            if !not_considered.is_empty() {
                println!("Not considered: {}", not_considered.join(", "));
            }
            println!("\n{}", dump(&report, &tree));
        }
        Ok(other) => println!("Now:    {other:?}"),
    }
}

// Reports fixed, each a regression test (`tests/fixtures/reports/`: the report as the player
// copied it, and its job file).

/// The plays along the answer's line up to its first draw, in words ("play Air Balloon").
fn plays_to_the_draw(report: &Report) -> Vec<String> {
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        ..
    }) = report.attempt()
    else {
        panic!("no odds: {:?}", report.attempt());
    };
    dump(report, &tree)
        .lines()
        .take_while(|line| !line.trim_start().starts_with("Draw"))
        .filter_map(|line| line.split(" [").next())
        .map(|line| line.trim().trim_start_matches("- ").to_string())
        .collect()
}

#[test]
fn lucario_node_67_plays_air_balloon_and_gravity_mountain_before_lillies() {
    // "Copy error" (owner, 2026-12-04): the engine refused Air Balloon's choice of Pokémon.
    // Both it and Gravity Mountain (a Stadium with no card file) thin the hand before the
    // Supporter's shuffle.
    let report = Report::load("tests/fixtures/reports/lucario-node-67-air-balloon.job.json");
    let plays = plays_to_the_draw(&report);
    for play in [
        "play Air Balloon",
        "play Gravity Mountain",
        "play Lillie's Determination",
    ] {
        assert!(plays.iter().any(|p| p == play), "{play}: {plays:?}");
    }
}
