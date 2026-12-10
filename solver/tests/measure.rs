//! The speed-up session's ten goals (`docs/solver.md`, "One model", "The speed-up session"),
//! measured by hand, never in CI: for each, its positions, odds to six decimals and time, all
//! ten at once (one thread each, as the session measured them; the times are for comparing
//! runs on one machine). Each is a kept node of the positions baseline, a report fixture or a
//! real node, so every ticket of the session has a before and after.
//!
//! `MEASURE_CAP=1000000 cargo test --release --test measure -- --ignored --nocapture`
//!
//! The cap defaults to the page's (`POSITION_CAP`); a goal that is Too big there shows its real
//! size at a higher one. `MEASURE_ONLY=<text>` runs only the goals whose label contains it.

use std::sync::Mutex;
use std::time::Instant;

use porytools_solver::solver::{Attempt, Expand, GoalAnswer, Horizon, Question, SpeedUps, rules_attempt};

mod common;
use common::report::{POSITION_CAP, Report};
use common::solver::{import_log, in_hand_all};

/// Where a goal is kept.
enum Kept {
    /// A report fixture's job file, under `tests/fixtures/reports/`.
    Report(&'static str),
    /// A real node of the wide run, the goal every name in hand (as the baseline keeps it).
    RealNode(&'static str, usize, &'static [&'static str]),
}

/// The ten goals, in the order of the session's table.
const GOALS: [(&str, Kept); 10] = [
    (
        "Lucario 23, Riolu and Makuhita",
        Kept::Report("lucario-node-23-riolu-and-makuhita.job.json"),
    ),
    (
        "Lucario 23, Riolu",
        Kept::Report("lucario-node-23-riolu-many-groups.job.json"),
    ),
    (
        "Lucario 26, 2 Riolu and Makuhita",
        Kept::Report("lucario-node-26-ultra-ball-prizes.job.json"),
    ),
    (
        "Lucario 67, Unfair Stamp",
        Kept::Report("lucario-node-67-air-balloon.job.json"),
    ),
    (
        "Festival Lead 25, 2 Applin",
        Kept::Report("flead-node-25-two-applin.job.json"),
    ),
    (
        "Alakazam-Dragapult 37, Kadabra and Dudunsparce",
        Kept::RealNode("alakazam-dragapult", 37, &["Kadabra", "Dudunsparce"]),
    ),
    (
        "Alakazam-Dragapult 37, Abra and Alakazam",
        Kept::RealNode("alakazam-dragapult", 37, &["Abra", "Alakazam"]),
    ),
    (
        "Alakazam-Mlucario 119, Dunsparce and Alakazam",
        Kept::RealNode("alakazam-mlucario", 119, &["Dunsparce", "Alakazam"]),
    ),
    (
        "Alakazam mirror 14, Abra",
        Kept::RealNode("alakazam-mirror", 14, &["Abra"]),
    ),
    (
        "Alakazam-Gengar 30, Abra",
        Kept::RealNode("alakazam-gengar", 30, &["Abra"]),
    ),
];

/// One goal's run within `cap`: positions and odds (or what came back instead), and the time.
fn measure(kept: &Kept, cap: u64) -> (String, f64) {
    let run = |question: &Question| {
        let started = Instant::now();
        let result = match rules_attempt(question, cap) {
            Ok(Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                positions,
            }) => format!("{positions} positions, {:.6}%", odds * 100.0),
            Ok(Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                positions,
            }) => format!("{positions} positions, already true"),
            Ok(Attempt::TooBig { solver }) => match solver.too_big.and_then(|t| t.widest) {
                Some(w) => format!("Too big ({}'s draw of {}, {} groups)", w.card, w.drawn, w.groups),
                None => "Too big".to_string(),
            },
            other => format!("{other:?}").chars().take(120).collect(),
        };
        (result, started.elapsed().as_secs_f64())
    };
    match kept {
        Kept::Report(job) => {
            let report = Report::load(&format!("tests/fixtures/reports/{job}"));
            run(&report.question())
        }
        Kept::RealNode(game, node, names) => {
            let cards = common::cards();
            let record = import_log(&cards, game);
            let goal = in_hand_all(names);
            run(&Question {
                cards: &cards,
                record: &record,
                node: Some(*node),
                goal: &goal,
                horizon: Horizon::ThisTurn,
                going: None,
                speed_ups: SpeedUps::ALL,
                expand: Expand::SHOWN,
            })
        }
    }
}

#[test]
#[ignore = "measuring by hand: the speed-up session's ten goals, minutes at a high cap"]
fn the_speed_up_sessions_ten_goals() {
    let cap: u64 = std::env::var("MEASURE_CAP")
        .ok()
        .map(|v| v.replace(['_', ','], "").parse().expect("MEASURE_CAP: a number"))
        .unwrap_or(POSITION_CAP);
    let only = std::env::var("MEASURE_ONLY").ok();
    let rows = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (i, (label, kept)) in GOALS.iter().enumerate() {
            if only.as_ref().is_some_and(|o| !label.contains(o.as_str())) {
                continue;
            }
            let rows = &rows;
            scope.spawn(move || {
                let (result, took) = measure(kept, cap);
                rows.lock()
                    .unwrap()
                    .push((i, format!("{label}: {result}, {took:.1} s")));
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort();
    println!("Cap {cap} positions");
    for (_, row) in rows {
        println!("{row}");
    }
}
