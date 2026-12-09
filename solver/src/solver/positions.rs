//! The positions baseline (`docs/solver.md`, "One model", "Order of the build"): the line
//! rules' odds on each kept node and how many positions they visited when the one model's
//! build started (M6b 14), kept in `solver/tests/fixtures/positions.json`. The tests that run
//! the kept nodes compare against it: a node that answered at the baseline and no longer does
//! (Too big) fails, and so do odds below the baseline's (no kept odds fall without the owner's
//! say); the rest is printed (the positions then and now, the biggest rises, the odds that
//! rose), to show where the time goes. The baseline stays as it was recorded;
//! `PORYTOOLS_REWRITE_POSITIONS=1` records it again, on purpose.
//!
//! It needs no reference search, so it also covers the real nodes of a stale game of the
//! wide run, which the comparison with the kept odds skips.

use serde::{Deserialize, Serialize};

use super::missed_lines::Source;

/// The baseline, relative to the crate.
pub const PATH: &str = "tests/fixtures/positions.json";

/// One kept node's run.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Positions {
    pub source: Source,
    /// Every name in hand, this turn; a report's goal is its job file's.
    pub goal: Vec<String>,
    /// The positions visited; none: no answer within the test's position cap (Too big, or an
    /// error).
    pub positions: Option<u64>,
    /// The line rules' odds (1 when the goal already holds); none with no answer.
    pub odds: Option<f64>,
}

impl Positions {
    /// A run that answered.
    pub fn answered(source: Source, goal: Vec<String>, positions: u64, odds: f64) -> Positions {
        Positions {
            source,
            goal,
            positions: Some(positions),
            odds: Some(odds),
        }
    }

    /// A run with no answer.
    pub fn unanswered(source: Source, goal: Vec<String>) -> Positions {
        Positions {
            source,
            goal,
            positions: None,
            odds: None,
        }
    }
}

/// What a test's runs say against the baseline.
#[derive(Debug, PartialEq)]
pub struct Compared {
    /// What fails the test, one line each: a node that answered at the baseline and doesn't
    /// now, odds below the baseline's, and a baseline out of step with the kept nodes (one
    /// new, one gone).
    pub problems: Vec<String>,
    /// For the test's output: the positions then and now, the biggest rises, the odds that
    /// rose.
    pub summary: String,
    /// The baseline with the test's entries recorded again.
    pub rewritten: Vec<Positions>,
}

/// A test's check: `found` holds every run it made, for the entries of the baseline it
/// `owns`; any other entry is left alone.
pub fn check(list: &[Positions], owns: impl Fn(&Positions) -> bool, found: &[Positions]) -> Compared {
    let key = |p: &Positions| (p.source.clone(), p.goal.clone());
    let mut problems = Vec::new();
    let (mut before, mut now) = (0u64, 0u64);
    let mut rises: Vec<(u64, u64, &Positions)> = Vec::new();
    let mut answers_now = 0;
    let mut higher: Vec<String> = Vec::new();
    for f in found {
        let Some(base) = list.iter().find(|b| key(b) == key(f)) else {
            problems.push(format!("new, not in the baseline: {:?} {:?}", f.source, f.goal));
            continue;
        };
        match (base.positions, f.positions) {
            (Some(b), Some(n)) => {
                before += b;
                now += n;
                if n > b {
                    rises.push((b, n, f));
                }
            }
            (Some(b), None) => problems.push(format!(
                "no answer now (Too big), answered in {b} positions at the baseline: {:?} {:?}",
                f.source, f.goal
            )),
            (None, Some(_)) => answers_now += 1,
            (None, None) => {}
        }
        if let (Some(b), Some(n)) = (base.odds, f.odds) {
            if n < b - 1e-9 {
                problems.push(format!(
                    "odds fell from the baseline's {b} to {n}: {:?} {:?}",
                    f.source, f.goal
                ));
            } else if n > b + 1e-9 {
                higher.push(format!("  odds {b} -> {n}: {:?} {:?}", f.source, f.goal));
            }
        }
    }
    for b in list.iter().filter(|b| owns(b)) {
        if !found.iter().any(|f| key(f) == key(b)) {
            problems.push(format!(
                "gone, still in the baseline: {:?} {:?}",
                b.source, b.goal
            ));
        }
    }
    rises.sort_by_key(|a| std::cmp::Reverse(a.1 - a.0));
    let mut summary = format!("positions: {before} at the baseline, {now} now");
    if answers_now > 0 {
        summary += &format!("; {answers_now} with no answer at the baseline answer now");
    }
    if !higher.is_empty() {
        summary += &format!("; {} with odds above the baseline's", higher.len());
    }
    for (b, n, f) in rises.iter().take(10) {
        summary += &format!("\n  {b} -> {n}: {:?} {:?}", f.source, f.goal);
    }
    for line in higher.iter().take(10) {
        summary += &format!("\n{line}");
    }
    let mut rewritten: Vec<Positions> = list.iter().filter(|b| !owns(b)).cloned().collect();
    rewritten.extend(found.iter().cloned());
    rewritten.sort_by_key(key);
    Compared {
        problems,
        summary,
        rewritten,
    }
}

/// The baseline at `path`; empty when there is none yet.
pub fn load(path: &str) -> Vec<Positions> {
    match std::fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).unwrap_or_else(|e| panic!("{path}: {e}")),
        Err(_) => Vec::new(),
    }
}

/// Whether the tests are recording the baseline again (`PORYTOOLS_REWRITE_POSITIONS`).
pub fn recording() -> bool {
    std::env::var_os("PORYTOOLS_REWRITE_POSITIONS").is_some()
}

/// Checks the baseline at `path` as `check` does: prints the summary and fails naming the
/// problems, or with `PORYTOOLS_REWRITE_POSITIONS` set, records the test's entries again.
pub fn check_file(path: &str, owns: impl Fn(&Positions) -> bool, found: &[Positions]) {
    let list = load(path);
    let compared = check(&list, owns, found);
    if recording() {
        if compared.rewritten != list {
            let lines: Vec<String> = compared
                .rewritten
                .iter()
                .map(|p| serde_json::to_string(p).unwrap())
                .collect();
            std::fs::write(path, format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
        }
        return;
    }
    println!("{}", compared.summary);
    assert!(
        compared.problems.is_empty(),
        "{path} (a node that answered must still answer, with odds no lower; for a kept node \
         added or removed, or a fall the owner accepts, rerun with \
         PORYTOOLS_REWRITE_POSITIONS=1):\n{}",
        compared.problems.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(n: usize) -> Source {
        Source::RealNode {
            game: "a-game".into(),
            node: n,
        }
    }

    fn node(n: usize, positions: Option<u64>) -> Positions {
        match positions {
            Some(positions) => Positions::answered(source(n), vec!["Riolu".into()], positions, 0.5),
            None => Positions::unanswered(source(n), vec!["Riolu".into()]),
        }
    }

    fn with_odds(n: usize, odds: f64) -> Positions {
        Positions::answered(source(n), vec!["Riolu".into()], 10, odds)
    }

    fn real_nodes(p: &Positions) -> bool {
        matches!(p.source, Source::RealNode { .. })
    }

    #[test]
    fn a_node_that_answered_at_the_baseline_and_is_now_too_big_is_a_problem() {
        let baseline = [node(1, Some(100)), node(2, Some(50))];
        let compared = check(&baseline, real_nodes, &[node(1, Some(100)), node(2, None)]);
        assert_eq!(compared.problems.len(), 1, "{:?}", compared.problems);
        assert!(
            compared.problems[0].starts_with("no answer now"),
            "{:?}",
            compared.problems
        );
    }

    #[test]
    fn more_or_fewer_positions_are_no_problem_and_the_rises_are_listed() {
        let baseline = [node(1, Some(100)), node(2, Some(50)), node(3, None)];
        let found = [node(1, Some(400)), node(2, Some(20)), node(3, Some(7))];
        let compared = check(&baseline, real_nodes, &found);
        assert!(compared.problems.is_empty(), "{:?}", compared.problems);
        assert!(
            compared
                .summary
                .starts_with("positions: 150 at the baseline, 420 now"),
            "{}",
            compared.summary
        );
        assert!(compared.summary.contains("100 -> 400"), "{}", compared.summary);
        assert!(!compared.summary.contains("50 -> 20"), "{}", compared.summary);
        assert!(
            compared
                .summary
                .contains("1 with no answer at the baseline answer now"),
            "{}",
            compared.summary
        );
    }

    #[test]
    fn odds_below_the_baselines_are_a_problem_and_odds_above_are_listed() {
        let baseline = [with_odds(1, 0.5), with_odds(2, 0.5), with_odds(3, 0.5)];
        let found = [with_odds(1, 0.4), with_odds(2, 0.6), with_odds(3, 0.5)];
        let compared = check(&baseline, real_nodes, &found);
        assert_eq!(compared.problems.len(), 1, "{:?}", compared.problems);
        assert!(
            compared.problems[0].starts_with("odds fell from the baseline's 0.5 to 0.4"),
            "{:?}",
            compared.problems
        );
        assert!(
            compared.summary.contains("1 with odds above the baseline's"),
            "{}",
            compared.summary
        );
        assert!(
            compared.summary.contains("odds 0.5 -> 0.6"),
            "{}",
            compared.summary
        );
    }

    #[test]
    fn a_kept_node_added_or_removed_puts_the_baseline_out_of_step() {
        let baseline = [node(1, Some(100)), node(2, Some(50))];
        let compared = check(&baseline, real_nodes, &[node(1, Some(100)), node(3, Some(5))]);
        assert_eq!(compared.problems.len(), 2, "{:?}", compared.problems);
        assert!(compared.problems[0].starts_with("new"), "{:?}", compared.problems);
        assert!(
            compared.problems[1].starts_with("gone"),
            "{:?}",
            compared.problems
        );
    }

    #[test]
    fn recording_again_keeps_the_entries_of_other_tests() {
        let board = Positions::answered(
            Source::SmallBoard { board: "a".into() },
            vec!["Riolu".into()],
            9,
            1.0,
        );
        let baseline = [board.clone(), node(1, Some(100))];
        let compared = check(&baseline, real_nodes, &[node(1, Some(120))]);
        assert_eq!(compared.rewritten, vec![board, node(1, Some(120))]);
    }
}
