//! Analysis reports reproduced (`.claude/skills/analysis-report/SKILL.md`): a job file written
//! by `web/scripts/repro/repro.ts` from a player's "Report issue" or "Copy error" JSON holds the
//! job the Replay page sent the solver. `Report::load` reads it, `Report::attempt` runs it as
//! `wasm::line_tree` does, and `dump` prints the line tree for reading.

use std::fmt::Write;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Command, Outcome, Pick, Session};
use porytools_solver::game::Record;
use porytools_solver::solver::{
    Attempt, Expand, Goal, Going, GroupCards, GroupSource, Horizon, LineStep, LineTree, Question, SolveError,
    SolverReport, SpeedUps, Thinning, reported_attempt, rules_attempt,
};
use serde::Deserialize;

/// The tests' own position cap, apart from the page's safety limit (`POSITION_CAP` in
/// `web/src/game/analysis.ts`; `docs/solver.md`, "Running it"); 250,000 until the owner raised
/// it with M8 06 (Alakazam MEG-56's Psychic Draw). The
/// positions baseline, the report fixtures and the kept comparisons are recorded at it, so
/// the page's cap moves neither them nor the test run's time.
pub const TEST_CAP: u64 = 500_000;

#[derive(Deserialize)]
struct JobFile {
    format: String,
    version: u32,
    job: Job,
    report: Said,
}

#[derive(Deserialize)]
struct Job {
    record: String,
    node: Option<usize>,
    goal: String,
    horizon: Horizon,
    cards: String,
    going: Option<Going>,
    /// The thinning option the page ran at; a report from before the option ran at "All
    /// thinning".
    #[serde(default)]
    thinning: Thinning,
}

/// What the player's report said.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub turn: String,
    pub goal_text: String,
    pub answer: Option<SaidAnswer>,
    pub error: Option<String>,
    pub feedback: String,
}

#[derive(Deserialize, Debug)]
pub struct SaidAnswer {
    pub odds: f64,
    pub line: Vec<String>,
}

/// A report's job, parsed as `wasm::line_tree` parses its arguments.
pub struct Report {
    pub cards: Cards,
    pub record: Record,
    pub node: Option<usize>,
    pub goal: Goal,
    pub horizon: Horizon,
    pub going: Option<Going>,
    pub thinning: Thinning,
    pub said: Said,
}

impl Report {
    /// Reads a job file: a path from the solver folder, or absolute.
    pub fn load(path: &str) -> Report {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let text = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()));
        let file: JobFile = serde_json::from_str(&text).unwrap();
        assert_eq!(
            (file.format.as_str(), file.version),
            ("porytools-report-job", 1),
            "not a report job file"
        );
        Report {
            cards: Cards::from_json(&file.job.cards).unwrap(),
            record: Record::from_json(&file.job.record).unwrap(),
            node: file.job.node,
            goal: serde_json::from_str(&file.job.goal).unwrap(),
            horizon: file.job.horizon,
            going: file.job.going,
            thinning: file.job.thinning,
            said: file.report,
        }
    }

    pub fn question(&self) -> Question<'_> {
        Question {
            cards: &self.cards,
            record: &self.record,
            node: self.node,
            goal: &self.goal,
            horizon: self.horizon,
            going: self.going,
            speed_ups: SpeedUps::ALL,
            expand: Expand::SHOWN,
            thinning: self.thinning,
        }
    }

    /// The run, as the page makes it (within its position cap).
    pub fn attempt(&self) -> Result<Attempt, SolveError> {
        rules_attempt(&self.question(), TEST_CAP)
    }

    /// The run as `wasm::line_tree` makes it: an error is `Attempt::Failed`, with the solver
    /// section where it was raised.
    pub fn reported(&self) -> Attempt {
        reported_attempt(&self.question(), TEST_CAP)
    }

    /// A session at the tree's node, the analyst's opponent passive, as the solver plays it.
    pub fn session<'c>(&'c self, tree: &LineTree) -> Session<'c> {
        let at = Session::at(&self.cards, tree.record.clone(), tree.node, None, 1).unwrap();
        let passive = at.state().turn_player().map(|p| 1 - p);
        Session::at(&self.cards, tree.record.clone(), tree.node, passive, 1).unwrap()
    }
}

/// The analyst's hand at the report's node, by card name.
pub fn hand(report: &Report) -> String {
    let at = Session::at(&report.cards, report.record.clone(), report.node, None, 1).unwrap();
    let Some(player) = at.state().turn_player() else {
        return String::new();
    };
    let names: Vec<String> = at.state().players[player as usize]
        .hand
        .iter()
        .map(|&id| name(&at, id))
        .collect();
    names.join(", ")
}

/// The turn player's Pokémon in play (Active first, each with what's attached), their deck's
/// size, and the commands the engine offers at the node with whether each is legal.
pub fn board(report: &Report) -> String {
    let at = Session::at(&report.cards, report.record.clone(), report.node, None, 1).unwrap();
    let Some(player) = at.state().turn_player() else {
        return String::new();
    };
    let me = &at.state().players[player as usize];
    let mut out = String::new();
    for pk in me.active.iter().chain(&me.bench) {
        let top = *pk.stack.last().unwrap();
        let attached: Vec<String> = pk.attached.iter().map(|&id| name(&at, id)).collect();
        let _ = write!(out, "{} [{}]; ", name(&at, top), attached.join(", "));
    }
    let _ = write!(out, "deck {}", me.deck.size());
    for (command, verdict) in at.legal_commands() {
        let _ = write!(
            out,
            "
        {command:?}: {verdict:?}"
        );
    }
    out
}

/// The line tree in words, one step a line, indented by depth: commands and choices by card
/// name, each option with its odds, each draw group with its chance, odds, name, thinning
/// count, example hand and the deck's size after it.
pub fn dump(report: &Report, tree: &LineTree) -> String {
    let mut out = String::new();
    let s = report.session(tree);
    step(&mut out, &report.cards, &s, &tree.root, 0);
    out
}

/// The report's solver section in words (`docs/solver.md`, "The report's solver section"):
/// an error's harmless stack and `NotExact`, then each draw with the line to it, its harmless
/// cards and stack, and each group's chance, odds, cards, example hand and source.
pub fn solver_section(cards: &Cards, solver: &SolverReport) -> String {
    let mut out = String::new();
    let prints = |list: &[String]| {
        if list.is_empty() {
            "none".to_string()
        } else {
            list.iter()
                .map(|p| print_name(cards, p))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let stack = |stack: &[Vec<String>]| {
        if stack.is_empty() {
            "empty".to_string()
        } else {
            stack
                .iter()
                .map(|p| format!("[{}]", prints(p)))
                .collect::<Vec<_>>()
                .join(" / ")
        }
    };
    if let Some(n) = &solver.not_exact {
        writeln!(out, "NotExact: {}'s draw counts {} apart", n.draw, n.card).unwrap();
    }
    if !solver.harmless.is_empty() || solver.not_exact.is_some() {
        writeln!(out, "Harmless stack at the error: {}", stack(&solver.harmless)).unwrap();
    }
    for draw in &solver.draws {
        let line = if draw.line.is_empty() {
            "(the node)".to_string()
        } else {
            draw.line.join(" > ")
        };
        writeln!(out, "{:?} ({}) after {line}", draw.kind, draw.card).unwrap();
        writeln!(out, "  harmless: {}", prints(&draw.harmless)).unwrap();
        writeln!(out, "  stack: {}", stack(&draw.stack)).unwrap();
        for group in &draw.groups {
            let source = match &group.source {
                GroupSource::Line { rules } => format!("line by {rules:?}"),
                GroupSource::Refused { card, step, reason } => format!("refused: {card}, {step} ({reason})"),
                GroupSource::Ceiling => "ceiling 0".to_string(),
            };
            let example = match &group.example {
                Outcome::Cards(p) => prints(p),
                other => format!("{other:?}"),
            };
            writeln!(
                out,
                "  * {} chance, then {}: {}{} | e.g. {example} | {source}",
                percent(group.chance),
                percent(group.odds),
                group_words(cards, &group.cards),
                group.thinning.map_or(String::new(), |n| format!(" thinning {n}")),
            )
            .unwrap();
        }
    }
    out
}

fn group_words(cards: &Cards, name: &[GroupCards]) -> String {
    if name.is_empty() {
        return "no out".to_string();
    }
    name.iter()
        .map(|c| {
            let names: Vec<String> = c.prints.iter().map(|p| print_name(cards, p)).collect();
            let what = if c.one_of {
                names.join(" or ")
            } else {
                names.join("/")
            };
            format!("{} {what}{}", c.count, if c.search { " (by search)" } else { "" })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn name(s: &Session, id: porytools_solver::game::Id) -> String {
    s.card(id).map_or_else(|| format!("#{id}"), |c| c.name.clone())
}

fn print_name(cards: &Cards, print: &str) -> String {
    cards
        .of_print(print)
        .map_or_else(|| print.to_string(), |c| c.name.clone())
}

fn command_words(s: &Session, command: &Command) -> String {
    match command {
        Command::PlayCard { card } => format!("play {}", name(s, *card)),
        Command::PlayBasic { card } => format!("bench {}", name(s, *card)),
        // Named by its top card: the Pokémon is its stack's bottom card (Dunsparce under
        // Dudunsparce).
        Command::UseAbility { pokemon } => {
            let top = s
                .state()
                .players
                .iter()
                .flat_map(|p| p.active.iter().chain(&p.bench))
                .find(|pk| pk.stack[0] == *pokemon)
                .and_then(|pk| pk.stack.last().copied())
                .unwrap_or(*pokemon);
            format!("use {}", name(s, top))
        }
        Command::AttachEnergy { card, onto } => format!("attach {} to {}", name(s, *card), name(s, *onto)),
        other => format!("{other:?}"),
    }
}

fn pick_words(cards: &Cards, s: &Session, pick: &Pick) -> String {
    match pick {
        Pick::Card(id) => name(s, *id),
        Pick::Print(print) => print_name(cards, print),
        other => format!("{other:?}"),
    }
}

fn percent(odds: f64) -> String {
    format!("{:.2}%", odds * 100.0)
}

fn step(out: &mut String, cards: &Cards, s: &Session, at: &LineStep, depth: usize) {
    let pad = "  ".repeat(depth);
    let mut s = s.clone();
    let mut at = at;
    loop {
        match at {
            LineStep::Command {
                odds, command, next, ..
            } => {
                writeln!(out, "{pad}{} [{}]", command_words(&s, command), percent(*odds)).unwrap();
                if let Err(e) = s.submit(command.clone()) {
                    writeln!(out, "{pad}  ! the engine refused it: {e:?}").unwrap();
                    return;
                }
                at = next;
            }
            LineStep::Choice { picks, next, .. } => {
                let words: Vec<String> = picks.iter().map(|p| pick_words(cards, &s, p)).collect();
                writeln!(out, "{pad}  choose: {}", words.join(", ")).unwrap();
                if let Err(e) = s.answer(picks) {
                    writeln!(out, "{pad}  ! the engine refused it: {e:?}").unwrap();
                    return;
                }
                at = next;
            }
            LineStep::Options { odds, options } => {
                writeln!(out, "{pad}options [{}]:", percent(*odds)).unwrap();
                for option in options {
                    writeln!(
                        out,
                        "{pad}- {:?} {} [{}], {} own steps",
                        option.play,
                        print_name(cards, &option.print),
                        percent(option.odds),
                        option.steps
                    )
                    .unwrap();
                    step(out, cards, &s, &option.line, depth + 1);
                }
                return;
            }
            LineStep::Chance {
                odds,
                kind,
                outcomes,
                no_way,
                ..
            } => {
                writeln!(out, "{pad}{kind:?} [{}]:", percent(*odds)).unwrap();
                for branch in outcomes {
                    let group = branch.group.as_ref().map(|g| {
                        g.iter()
                            .map(|c| {
                                let names: Vec<String> =
                                    c.prints.iter().map(|p| print_name(cards, p)).collect();
                                let what = if c.one_of {
                                    names.join(" or ")
                                } else {
                                    names.join("/")
                                };
                                format!("{} {what}{}", c.count, if c.search { " (by search)" } else { "" })
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    });
                    let example = match &branch.outcome {
                        Outcome::Cards(prints) => prints
                            .iter()
                            .map(|p| print_name(cards, p))
                            .collect::<Vec<_>>()
                            .join(", "),
                        other => format!("{other:?}"),
                    };
                    let mut after = s.clone();
                    let called = after.call(branch.outcome.clone());
                    let deck = after
                        .state()
                        .turn_player()
                        .map(|p| after.state().players[p as usize].deck.size());
                    writeln!(
                        out,
                        "{pad}* {} chance, then {}: {}{}{} | e.g. {example}{}",
                        percent(branch.chance),
                        percent(branch.odds),
                        group.as_deref().filter(|g| !g.is_empty()).unwrap_or("no out"),
                        branch.groups.map_or(String::new(), |n| format!(" ({n} groups)")),
                        branch
                            .thinning
                            .map_or(String::new(), |n| format!(" thinning {n}")),
                        deck.map_or(String::new(), |n| format!(" | deck {n}")),
                    )
                    .unwrap();
                    if let Err(e) = called {
                        writeln!(out, "{pad}  ! the engine refused the outcome: {e:?}").unwrap();
                    } else if let Some(next) = &branch.next {
                        step(out, cards, &after, next, depth + 1);
                    }
                }
                if let Some(r) = no_way {
                    writeln!(
                        out,
                        "{pad}* no way: {} outcomes, {} chance, then {}",
                        r.count,
                        percent(r.chance),
                        percent(r.odds)
                    )
                    .unwrap();
                }
                return;
            }
            LineStep::End { reached } => {
                writeln!(
                    out,
                    "{pad}end ({})",
                    if *reached {
                        "goal reached"
                    } else {
                        "goal not reached"
                    }
                )
                .unwrap();
                return;
            }
        }
    }
}
