//! Helpers shared by the import and engine tests.
#![allow(dead_code)]

pub mod engine;
pub mod solver;
pub mod wide_run;

use porytools_solver::card_data::Cards;
use porytools_solver::import::{Answer, ImportResult, Question};

pub fn read(path: &str) -> String {
    let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn cards() -> Cards {
    Cards::from_json(&read("../web/public/data/cards.json")).unwrap()
}

/// A decklist in Limitless text ("3 Grookey TWM 14") as `[print, count]` pairs.
pub fn decklist(text: &str) -> Vec<(String, u32)> {
    text.lines()
        .filter_map(|l| {
            let mut words: Vec<&str> = l.split_whitespace().collect();
            let count: u32 = words.first()?.parse().ok()?;
            let number = words.pop()?;
            let set = words.pop()?;
            Some((format!("{set}-{number}"), count))
        })
        .collect()
}

/// Every open question answered with the pick the record uses for now.
pub fn answer_all(result: &ImportResult) -> Vec<Answer> {
    result
        .questions
        .iter()
        .map(|q| Answer {
            key: q.key.clone(),
            pick: q.current.clone(),
        })
        .collect()
}

/// The 1-based line of the n-th (0-based) occurrence of `text` in the log.
pub fn line_of(log: &str, text: &str, n: usize) -> usize {
    log.lines()
        .enumerate()
        .filter(|(_, l)| l.trim() == text)
        .nth(n)
        .unwrap_or_else(|| panic!("{text:?} #{n} not in the log"))
        .0
        + 1
}

/// The questions asked on the first line that reads `text`.
pub fn asked_at<'r>(r: &'r ImportResult, log: &str, text: &str) -> Vec<&'r Question> {
    let line = line_of(log, text, 0);
    r.questions.iter().filter(|q| q.key.line == line).collect()
}
pub mod report;
