//! Reproduces an Analysis report (`.claude/skills/analysis-report/SKILL.md`): runs the job
//! file `web/scripts/repro/repro.ts` wrote, as the page did, and prints what the report said
//! and the line tree and the solver section now. Run by hand, never in CI:
//!
//! `REPORT=<job.json> cargo test --release --test report -- --ignored --nocapture`

mod common;
use common::report::{Report, TEST_CAP, board, dump, hand, solver_section};
use porytools_solver::solver::missed_lines::Source;
use porytools_solver::solver::positions::{self, Positions};
use porytools_solver::solver::{Attempt, GoalAnswer, Thinning, rules_attempt};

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
    println!("Hand:   {}", hand(&report));
    println!("Board:  {}", board(&report));
    if !said.feedback.is_empty() {
        println!("Player: {}", said.feedback);
    }
    match report.reported() {
        Attempt::Failed { message, solver } => {
            println!("Now:    error: {message}");
            println!("\nSolver:\n{}", solver_section(&report.cards, &solver));
        }
        Attempt::Answer {
            answer:
                GoalAnswer::Odds {
                    odds,
                    tree,
                    outs,
                    not_considered,
                    skipped,
                    solver,
                    ..
                },
            positions,
        } => {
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
            for skip in &skipped {
                println!("Skipped: {}, {} ({})", skip.card, skip.step, skip.reason);
            }
            println!("\n{}", dump(&report, &tree));
            println!("Solver:\n{}", solver_section(&report.cards, &solver));
        }
        other => println!("Now:    {other:?}"),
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
fn lucario_node_67_plays_air_balloon_and_not_gravity_mountain_before_lillies() {
    // "Copy error" (owner, 2026-12-04): the engine refused Air Balloon's choice of Pokémon. Air
    // Balloon (its card file changes only Retreat Costs) thins the hand before the Supporter's
    // shuffle; Gravity Mountain has no card file, so it isn't played as a thin (#119; owner,
    // 2026-12-10: "better that it doesn't thin when we don't know what it does").
    let report = Report::load("tests/fixtures/reports/lucario-node-67-air-balloon.job.json");
    let plays = plays_to_the_draw(&report);
    for play in ["play Air Balloon", "play Lillie's Determination"] {
        assert!(plays.iter().any(|p| p == play), "{play}: {plays:?}");
    }
    assert!(!plays.iter().any(|p| p == "play Gravity Mountain"), "{plays:?}");
}

#[test]
fn lucario_node_65_benches_solrock_and_makuhita_and_attaches_air_balloon_before_lillies() {
    // Owner, 2026-12-10 (#118), "Mega Lucario ex can attack with Mega Brave, this turn" at "No
    // thinning searches": the answer played Lillie's Determination with Solrock, a spare
    // Makuhita, Air Balloon and Gravity Mountain in the hand (93.36%). One free-thin rule for
    // every goal, from the ways left: no way needs Makuhita or the Bench room it takes, so it is
    // benched first. Lunar Cycle, an out not spent, requires Solrock only by name in play, so
    // benching it is a free thin too while the Bench keeps room (owner, 2026-12-10; benching it
    // is known: only its attack is unsupported). Air Balloon too (#120): a lower Retreat Cost
    // can only help the ways left (owner, 2026-12-10), and no way reads a Tool. Not Gravity
    // Mountain: it has no card file (#119).
    let mut report = Report::load("tests/fixtures/reports/lucario-node-65-solrock-thin.job.json");
    let plays = plays_to_the_draw(&report);
    let lillies = plays.iter().position(|p| p == "play Lillie's Determination");
    assert!(!plays.iter().any(|p| p == "play Gravity Mountain"), "{plays:?}");
    for bench in ["bench Solrock", "bench Makuhita", "play Air Balloon"] {
        let at = plays.iter().position(|p| p == bench);
        assert!(
            matches!((at, lillies), (Some(b), Some(l)) if b < l),
            "{bench}: {plays:?}"
        );
    }
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, .. },
        ..
    }) = report.attempt()
    else {
        panic!("{:?}", report.attempt());
    };
    println!("node 65 at No thinning searches: {odds}");
    // Above #118's 94.70%.
    assert!(odds > 0.9471, "{odds}");
    // No thin at "No thinning": both go back into the deck with the hand. Lunar Cycle would
    // discard the one card the goal is missing, so no play is made toward it either (#122).
    report.thinning = Thinning::None;
    let plays = plays_to_the_draw(&report);
    assert!(
        plays.iter().any(|p| p == "play Lillie's Determination"),
        "{plays:?}"
    );
    for bench in ["bench Solrock", "bench Makuhita", "play Air Balloon"] {
        assert!(!plays.iter().any(|p| p == bench), "{bench}: {plays:?}");
    }
}

#[test]
fn lucario_node_26_ultra_ball_never_prizes_more_copies_than_can_be_prized() {
    // "Copy error" (owner, 2026-12-05): the engine refused Ultra Ball's draw. Its search deals
    // the unknown Prizes, where at most 3 of the 4 MEG-116 can be; a draw group with all 4
    // prized has chance 0, and its example hand is one the engine can't deal. Then too big for
    // the page (529,052 positions): Air Balloon and Gravity Mountain, harmless but seen going
    // back into the deck with Lillie's, were classes of their own in every Prizes chance; they
    // are counted with the harmless cards there now (M6a 19). 62.52%, Ultra Ball first.
    // Too big for the page again since #81 (398,961 positions: the thinnable cards kept apart
    // before the first deck search, up to enough with the 6 unknown prizes); the owner judges
    // that from the positions baseline. Within the tests' cap since it was raised to 500,000
    // (M8 06).
    let report = Report::load("tests/fixtures/reports/lucario-node-26-ultra-ball-prizes.job.json");
    let attempt = rules_attempt(&report.question(), TEST_CAP);
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, skipped, .. },
        positions,
    }) = attempt
    else {
        panic!("{attempt:?}");
    };
    println!("{odds} in {positions} positions");
    assert!(positions <= TEST_CAP, "{positions}");
    assert!((odds - 0.6252).abs() < 5e-5, "{odds}");
    // No line skipped (M6a 18: the source fix, not a skip).
    assert!(skipped.is_empty(), "{skipped:?}");
}

#[test]
fn lucario_node_23_riolu_answers_with_tens_of_thousands_of_prizes_groups() {
    // Owner, 2026-12-09: "finding odds" kept ticking past 100 s on the page. Fighting Gong's
    // Prizes chance has 39,397 groups here (the thinnable cards kept apart, #81), valued in a
    // few seconds; putting them together for the tree then compared every group with every
    // other. Riolu is found unless all 3 are among the 6 Prizes, of the 52 cards unseen.
    let report = Report::load("tests/fixtures/reports/lucario-node-23-riolu-many-groups.job.json");
    let started = std::time::Instant::now();
    let attempt = report.attempt();
    let took = started.elapsed();
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, .. },
        positions,
    }) = attempt
    else {
        panic!("{attempt:?}");
    };
    println!("{odds} in {positions} positions, {took:?}");
    let all_prized = 120.0 / (52.0 * 51.0 * 50.0);
    assert!((odds - (1.0 - all_prized)).abs() < 1e-9, "{odds}");
    assert!(took.as_secs() < 60, "{took:?}");
}

#[test]
fn lucario_node_23_riolu_and_makuhita_is_no_longer_not_exact() {
    // The speed-up session's goal (#60, #104): benching Lunatone between Fighting Gong's
    // `Prizes` chance and Lunatone's draw raised the Tools limit, so Lunatone's draw counted
    // Air Balloon apart: `NotExact`, within seconds at "No thinning searches". The limits err
    // high now: at the tests' cap it is Too big (Fighting Gong's `Prizes` chance has tens of
    // thousands of groups), never `NotExact`.
    use porytools_solver::solver::Thinning;
    let mut report = Report::load("tests/fixtures/reports/lucario-node-23-riolu-and-makuhita.job.json");
    report.thinning = Thinning::NoSearches;
    let attempt = report.attempt();
    assert!(
        matches!(attempt, Ok(Attempt::TooBig { .. } | Attempt::Answer { .. })),
        "{attempt:?}"
    );
}

#[test]
fn alakazam_node_170_plays_run_away_draw() {
    // A player's report (2026-12-09): Run Away Draw was legal but no rule proposed it, as its
    // script does more than draw (it shuffles Dudunsparce and its attached cards into the
    // deck), so the answer was 0% with no line. Rule 5 now tries every drawing Ability.
    let report = Report::load("tests/fixtures/reports/alakazam-node-170-run-away-draw.job.json");
    let plays = plays_to_the_draw(&report);
    assert_eq!(plays, ["use Dudunsparce"], "{plays:?}");
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, .. },
        ..
    }) = report.attempt()
    else {
        panic!("{:?}", report.attempt());
    };
    assert!(odds > 0.0, "{odds}");
}

#[test]
fn no_report_fixture_answers_worse_than_at_the_positions_baseline() {
    // Every fixed report's job, run as the page runs it, against the positions baseline
    // (`solver::positions`). Each on its own thread: the slowest sets the time.
    let folder = format!("{}/tests/fixtures/reports", env!("CARGO_MANIFEST_DIR"));
    let mut jobs: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter_map(|file| file.file_name().into_string().ok())
        .filter(|name| name.ends_with(".job.json"))
        .collect();
    jobs.sort();
    let run = |job: &String| {
        let report = Report::load(&format!("tests/fixtures/reports/{job}"));
        let source = Source::Report { report: job.clone() };
        let goal = vec![report.said.goal_text.clone()];
        match report.attempt() {
            Ok(Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                positions,
            }) => Positions::answered(source, goal, positions, odds),
            Ok(Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                positions,
            }) => Positions::answered(source, goal, positions, 1.0),
            Ok(Attempt::TooBig { .. }) => Positions::unanswered(source, goal),
            other => panic!("{job}: {other:?}"),
        }
    };
    let visited: Vec<Positions> = std::thread::scope(|scope| {
        let threads: Vec<_> = jobs.iter().map(|job| scope.spawn(move || run(job))).collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), positions::PATH);
    positions::check_file(&path, |p| matches!(p.source, Source::Report { .. }), &visited);
}

#[test]
fn a_report_job_runs_at_its_thinning_level_and_one_from_before_the_option_at_all() {
    // The thinning option (#103): the page's job carries its level, and the reproduced run uses
    // it. The kept fixtures are from before the option, so they run at "All thinning".
    use porytools_solver::solver::Thinning;
    let path = "tests/fixtures/reports/lucario-node-67-air-balloon.job.json";
    let old = Report::load(path);
    assert_eq!(old.thinning, Thinning::All);
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let mut file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(full).unwrap()).unwrap();
    file["job"]["thinning"] = "none".into();
    let copy = std::env::temp_dir().join("porytools-report-thinning-none.job.json");
    std::fs::write(&copy, file.to_string()).unwrap();
    let report = Report::load(copy.to_str().unwrap());
    assert_eq!(report.thinning, Thinning::None);
    assert_eq!(report.question().thinning, Thinning::None);
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, .. },
        ..
    }) = report.attempt()
    else {
        panic!("no answer");
    };
    // Lucario node 67 at "No thinning", as the speed-up session measured it.
    assert!((odds - 0.3195).abs() < 0.00005, "{odds}");
}
