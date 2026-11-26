//! PTCG Live log import (`docs/live-import.md`): a Live log and your decklist → a game
//! record with no guesses in it.
//!
//! - `log` reads the sentences; `build` turns them into actions in one pass, making a
//!   choice point wherever the log allows more than one table.
//! - Here, the search: find a line of picks that fits the whole log (later lines rule out
//!   earlier picks, so this is inference forwards and backwards), then, for each choice in
//!   game order, check whether another pick also fits the whole log. If none does, the
//!   choice is settled; otherwise it's a **guess**, asked as a question. Answers fix picks
//!   and the whole thing re-runs.

pub mod build;
pub mod cards;
pub mod log;
pub mod table;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::game::record::{Contents, FORMAT, Node, PlayerInfo, Source, Start, VERSION};
use crate::game::{Print, Record, Viewer};
pub use build::{ChoiceKey, Pick, Stop};
use build::{Input, Run};
use cards::Cards;

/// The search gives up after this many passes over the log (each pass is fast; this only
/// guards against a log with very many independent guesses).
const MAX_PASSES: usize = 20_000;

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Answer {
    pub key: ChoiceKey,
    pub pick: Pick,
}

/// What the importer needs besides the log and the card data.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportInput {
    pub decklist: Contents,
    /// Your six prizes as far as you filled them in (`null`: unknown).
    #[serde(default)]
    pub prizes: Vec<Option<Print>>,
    #[serde(default)]
    pub answers: Vec<Answer>,
}

/// A guess: a choice that more than one pick fits.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Question {
    pub key: ChoiceKey,
    /// The Live log line it comes from.
    pub text: String,
    /// The node of the action in question: the board shows the state before it.
    pub node: usize,
    pub prompt: String,
    /// Every pick that fits the whole log (given the earlier answers).
    pub options: Vec<Pick>,
    /// The pick the record uses for now.
    pub current: Pick,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportResult {
    /// The game as far as it could be imported, with the current picks for open questions.
    pub record: Record,
    /// The guesses still open, in game order.
    pub questions: Vec<Question>,
    /// Where and why the import stopped early (an unreadable line, a contradiction).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Stop>,
    /// Cards whose effects were used but aren't in the importer's table yet.
    pub unknown_cards: Vec<String>,
}

pub fn import(log_text: &str, cards: &Cards, input: &ImportInput) -> ImportResult {
    let answers: BTreeMap<ChoiceKey, Pick> = input
        .answers
        .iter()
        .map(|a| (a.key.clone(), a.pick.clone()))
        .collect();
    let read = match log::read(log_text) {
        Ok(l) => l,
        Err(u) => {
            // Not readable at all: an empty record, and why.
            let empty = log::Log {
                names: [String::new(), String::new()],
                entries: Vec::new(),
                unreadable: None,
            };
            let inp = Input {
                log: &empty,
                cards,
                decklist: &input.decklist,
                prizes: &input.prizes,
                answers: &answers,
            };
            let stop = Stop {
                line: u.line,
                text: u.text,
                message: u.message,
                hard: true,
            };
            return result(&build::run(&inp, &[]), input, Vec::new(), Some(stop));
        }
    };
    let answers: BTreeMap<ChoiceKey, Pick> = input
        .answers
        .iter()
        .map(|a| (a.key.clone(), a.pick.clone()))
        .collect();
    let inp = Input {
        log: &read,
        cards,
        decklist: &input.decklist,
        prizes: &input.prizes,
        answers: &answers,
    };
    let unreadable = read.unreadable.clone().map(|u| Stop {
        line: u.line,
        text: u.text,
        message: u.message,
        hard: true,
    });
    let mut passes = 0;
    let run = match first_fit(&inp, &[], &mut passes) {
        Ok(run) => run,
        Err(furthest) => {
            let stop = furthest.failed.clone();
            return result(&furthest, input, Vec::new(), stop);
        }
    };
    let picks: Vec<usize> = run.points.iter().map(|p| p.picked).collect();
    let mut questions = Vec::new();
    for (i, point) in run.points.iter().enumerate() {
        if point.forced {
            continue;
        }
        let mut fits = vec![point.picked];
        for j in 0..point.options.len() {
            if j == point.picked {
                continue;
            }
            let mut prefix = picks[..i].to_vec();
            prefix.push(j);
            if first_fit(&inp, &prefix, &mut passes).is_ok() {
                fits.push(j);
            }
        }
        if fits.len() > 1 {
            fits.sort();
            let text = log_text
                .lines()
                .nth(point.key.line - 1)
                .unwrap_or_default()
                .trim()
                .to_string();
            questions.push(Question {
                key: point.key.clone(),
                text,
                node: point.node,
                prompt: point.prompt.clone(),
                options: fits.iter().map(|&j| point.options[j].clone()).collect(),
                current: point.options[point.picked].clone(),
            });
        }
    }
    result(&run, input, questions, unreadable)
}

/// The first line of picks (extending `prefix`, in order) that fits the whole log, or the
/// pass that got furthest.
fn first_fit(inp: &Input, prefix: &[usize], passes: &mut usize) -> Result<Run, Box<Run>> {
    let mut decisions = prefix.to_vec();
    let mut furthest: Option<Run> = None;
    loop {
        let run = build::run(inp, &decisions);
        *passes += 1;
        let Some(stop) = &run.failed else {
            return Ok(run);
        };
        // Backtrack: the last choice past the prefix with an untried option.
        let next = (prefix.len()..run.points.len()).rev().find_map(|j| {
            let p = &run.points[j];
            (!p.forced && p.picked + 1 < p.options.len()).then(|| {
                let mut d: Vec<usize> = run.points[..j].iter().map(|p| p.picked).collect();
                d.push(p.picked + 1);
                d
            })
        });
        let hard = stop.hard;
        if furthest
            .as_ref()
            .is_none_or(|f| run.actions.len() > f.actions.len())
        {
            furthest = Some(run);
        }
        match next {
            Some(d) if !hard && *passes < MAX_PASSES => decisions = d,
            _ => return Err(Box::new(furthest.expect("set above"))),
        }
    }
}

fn result(run: &Run, input: &ImportInput, questions: Vec<Question>, stop: Option<Stop>) -> ImportResult {
    let record = Record {
        format: FORMAT.to_string(),
        version: VERSION,
        viewpoint: Viewer::Player(log::YOU),
        source: Source::PtcglImport,
        players: [
            PlayerInfo {
                decklist: Some(input.decklist.clone()),
            },
            PlayerInfo::default(),
        ],
        start: start_of(&run.start),
        nodes: run
            .actions
            .iter()
            .map(|a| Node {
                parent: None,
                label: None,
                action: a.clone(),
            })
            .collect(),
    };
    let unknown_cards = run
        .used
        .iter()
        .filter(|n| !table::KNOWN.contains(&n.as_str()))
        .cloned()
        .collect();
    ImportResult {
        record,
        questions,
        stop,
        unknown_cards,
    }
}

fn start_of(players: &[crate::game::record::StartPlayer; 2]) -> Start {
    Start {
        players: players.clone(),
    }
}
