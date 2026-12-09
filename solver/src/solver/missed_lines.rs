//! The known missed lines (`docs/solver.md`, "Missed lines"), kept in
//! `solver/tests/fixtures/missed-lines.json` for the owner's review. The tests compare the
//! line rules with the reference search's kept odds and own the entries they find; the owner
//! adds reports from feedback by hand and sets each entry's state. A rewrite
//! (`PORYTOOLS_REWRITE=1`) keeps every entry a test doesn't own, and the owner's fields of the
//! ones it does.

use serde::{Deserialize, Serialize};

/// The list, relative to the crate.
pub const PATH: &str = "tests/fixtures/missed-lines.json";

/// Where a missed line came from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Source {
    /// A small board (`solver/src/solver/tests/small_boards.rs`), by name.
    SmallBoard { board: String },
    /// A node of a real Live game (`solver/tests/fixtures/live/<game>.txt`).
    RealNode { game: String, node: usize },
    /// A player's report ("Report issue"), added by hand: the report's file under
    /// `solver/tests/fixtures/reports/`, or what identifies it.
    Report { report: String },
}

/// The owner's verdict on a missed line.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Found or confirmed, not fixed yet.
    #[default]
    Known,
    /// Fixed by this line rule (a report's entry; a test's entry leaves the list once fixed).
    FixedBy(String),
    /// Left as it is, on purpose.
    Accepted,
}

/// One missed line.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissedLine {
    pub source: Source,
    /// The names in hand, this turn: every one, or with `or` any of them.
    pub goal: Vec<String>,
    /// The goal is an `or` of the names, not an `and`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub or: bool,
    /// The line rules' odds.
    pub solver_odds: f64,
    /// Best play's odds, when known: the reference search's kept odds, or a report's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_odds: Option<f64>,
    /// The better line, when known (the owner's or a report's words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub better_line: Option<String>,
    #[serde(default)]
    pub state: State,
    /// The owner's notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Odds read as the same: a chance's outcomes summed in another order differ by rounding.
fn same_odds(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// A test's check of the list: `found` holds every missed line it finds, among the entries it
/// `owns` (by source and goal shape). The list's entries it owns must be exactly those (same sources, goals and odds);
/// any other entry is left alone. Returns what's out of date, one line each (empty when
/// current), and the list rewritten: the owned entries replaced by `found`, keeping the
/// owner's fields (state, better line, note) of an entry found again.
pub fn check(
    list: &[MissedLine],
    owns: impl Fn(&MissedLine) -> bool,
    found: &[MissedLine],
) -> (Vec<String>, Vec<MissedLine>) {
    let key = |m: &MissedLine| (m.source.clone(), m.goal.clone(), m.or);
    let mut problems = Vec::new();
    for f in found {
        match list.iter().find(|m| key(m) == key(f)) {
            None => problems.push(format!(
                "new: {:?} {}, {} vs the reference's {:?}",
                f.source,
                goal_text(f),
                f.solver_odds,
                f.reference_odds
            )),
            Some(m)
                if !same_odds(m.solver_odds, f.solver_odds)
                    || m.reference_odds
                        .zip(f.reference_odds)
                        .is_some_and(|(a, b)| !same_odds(a, b))
                    || m.reference_odds.is_some() != f.reference_odds.is_some() =>
            {
                problems.push(format!(
                    "changed: {:?} {}, listed {} vs {:?}, now {} vs {:?}",
                    f.source,
                    goal_text(f),
                    m.solver_odds,
                    m.reference_odds,
                    f.solver_odds,
                    f.reference_odds
                ))
            }
            Some(_) => {}
        }
    }
    for m in list.iter().filter(|m| owns(m)) {
        if !found.iter().any(|f| key(f) == key(m)) {
            problems.push(format!(
                "gone (no longer below the reference): {:?} {}",
                m.source,
                goal_text(m)
            ));
        }
    }
    let mut rewritten: Vec<MissedLine> = list.iter().filter(|m| !owns(m)).cloned().collect();
    for f in found {
        let mut entry = f.clone();
        if let Some(m) = list.iter().find(|m| key(m) == key(f)) {
            entry.state = m.state.clone();
            entry.better_line = m.better_line.clone();
            entry.note = m.note.clone();
        }
        rewritten.push(entry);
    }
    rewritten.sort_by_key(key);
    (problems, rewritten)
}

fn goal_text(m: &MissedLine) -> String {
    format!("{:?}{}", m.goal, if m.or { " (or)" } else { "" })
}

/// Checks the list at `path` as `check` does, and fails naming what's out of date, or with
/// `PORYTOOLS_REWRITE` set, writes it.
pub fn check_file(path: &str, owns: impl Fn(&MissedLine) -> bool, found: &[MissedLine]) {
    let list: Vec<MissedLine> = match std::fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).unwrap_or_else(|e| panic!("{path}: {e}")),
        Err(_) => Vec::new(),
    };
    let (problems, rewritten) = check(&list, owns, found);
    if std::env::var_os("PORYTOOLS_REWRITE").is_some() {
        if rewritten != list {
            std::fs::write(path, serde_json::to_string_pretty(&rewritten).unwrap() + "\n").unwrap();
        }
        return;
    }
    assert!(
        problems.is_empty(),
        "{path} is out of date (review, then rerun with PORYTOOLS_REWRITE=1):\n{}",
        problems.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(name: &str, solver: f64, reference: f64) -> MissedLine {
        MissedLine {
            source: Source::SmallBoard { board: name.into() },
            goal: vec!["Riolu".into()],
            or: false,
            solver_odds: solver,
            reference_odds: Some(reference),
            better_line: None,
            state: State::Known,
            note: None,
        }
    }

    fn report() -> MissedLine {
        MissedLine {
            source: Source::Report {
                report: "node-44.json".into(),
            },
            goal: vec!["Solrock".into(), "Riolu".into()],
            or: false,
            solver_odds: 0.87,
            reference_odds: None,
            better_line: Some("Ultra Ball for Meowth ex first".into()),
            state: State::Known,
            note: None,
        }
    }

    fn small_boards(m: &MissedLine) -> bool {
        matches!(m.source, Source::SmallBoard { .. })
    }

    #[test]
    fn a_list_with_exactly_what_the_test_finds_is_current() {
        let list = vec![report(), board("a", 0.3, 0.5)];
        let (problems, _) = check(&list, small_boards, &[board("a", 0.3, 0.5)]);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_new_changed_or_gone_missed_line_makes_the_list_out_of_date() {
        let list = vec![board("a", 0.3, 0.5), board("b", 0.1, 0.2)];
        let found = [board("a", 0.4, 0.5), board("c", 0.0, 1.0)];
        let (problems, _) = check(&list, small_boards, &found);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].starts_with("changed"), "{problems:?}");
        assert!(problems[1].starts_with("new"), "{problems:?}");
        assert!(problems[2].starts_with("gone"), "{problems:?}");
    }

    #[test]
    fn a_rewrite_keeps_reports_added_by_hand_and_the_owners_fields() {
        let mut accepted = board("a", 0.3, 0.5);
        accepted.state = State::Accepted;
        accepted.note = Some("needs a rule for the kit's Supporter".into());
        let list = vec![report(), accepted.clone(), board("gone", 0.1, 0.2)];
        let (_, rewritten) = check(&list, small_boards, &[board("a", 0.35, 0.5)]);
        let mut expected = accepted;
        expected.solver_odds = 0.35;
        assert_eq!(rewritten, vec![expected, report()]);
    }

    #[test]
    fn an_or_goal_is_its_own_entry_and_a_test_of_and_goals_leaves_it_alone() {
        let mut or = board("a", 0.6, 0.7);
        or.or = true;
        let list = vec![board("a", 0.3, 0.5), or.clone()];
        let ands = |m: &MissedLine| small_boards(m) && !m.or;
        let (problems, rewritten) = check(&list, ands, &[board("a", 0.3, 0.5)]);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(rewritten, list);
        let json = serde_json::to_string(&rewritten).unwrap();
        assert_eq!(json.matches("\"or\":true").count(), 1, "{json}");
        assert!(!json.contains("\"or\":false"), "{json}");
    }

    #[test]
    fn a_report_entry_reads_from_json_with_only_what_is_known() {
        let json = r#"[{"source":{"kind":"report","report":"node-44.json"},"goal":["Riolu"],"solverOdds":0.5,"betterLine":"Lillie's first"}]"#;
        let list: Vec<MissedLine> = serde_json::from_str(json).unwrap();
        assert_eq!(list[0].state, State::Known);
        assert_eq!(list[0].reference_odds, None);
    }
}
