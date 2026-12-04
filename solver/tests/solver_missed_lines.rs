//! The missed-lines list on real nodes (ticket M6a 08, `docs/solver.md`, "Missed lines"): the
//! line rules on every kept comparison of the wide run (`common::wide_run`), against the
//! plain search's kept odds. Above is a failure (it breaks soundness); below is a missed line,
//! listed in `tests/fixtures/missed-lines.json` for the owner's review. No reference search
//! runs here. Stale games (`print_the_stale_games` in `solver_speed_ups.rs`) are skipped, and
//! their listed entries kept as they are until the game is rerun.

use porytools_solver::solver::missed_lines::{self, MissedLine, Source};
use porytools_solver::solver::{Attempt, Expand, GoalAnswer, Horizon, Question, SpeedUps, rules_attempt};

mod common;
use common::cards;
use common::report::POSITION_CAP;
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
            };
            let odds = match rules_attempt(&question, POSITION_CAP) {
                Ok(Attempt::BeforeFirstSearch) => continue,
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
    let owns = |s: &Source| matches!(s, Source::RealNode { game, .. } if current.contains(&game.as_str()));
    missed_lines::check_file(&path, owns, &found);
}
