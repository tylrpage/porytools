//! The wide run's kept comparisons (`docs/solver.md`, "Testing a speed-up"): every node and
//! goal of six real games where the plain search finished within its budget, with its odds.
//! The plain search changes only with the engine or a card file, so each game also keeps a
//! fingerprint of the card files its record uses: a game whose card files changed since its
//! run is stale, and the tests on the kept odds skip it until it's rerun, by hand, one game
//! at a time (owner, 2026-12-04: never automatically, since a shared card makes many games
//! stale at once). An engine change still needs the whole run.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use porytools_solver::game::Record;

use super::read;

/// The games of the wide run.
pub const GAMES: [&str; 6] = [
    "mlucario-ceruledge",
    "alakazam-mlucario",
    "alakazam-dragapult",
    "alakazam-gengar",
    "alakazam-mirror",
    "alakazam-hydrapple",
];

/// The kept comparisons, relative to the crate.
pub const REFERENCE: &str = "tests/fixtures/speed-ups-reference.json";

/// Each game's card files fingerprint at its run, relative to the crate.
pub const FINGERPRINTS: &str = "tests/fixtures/speed-ups-reference-cards.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Reference {
    pub game: String,
    pub node: usize,
    pub goal: Vec<String>,
    pub odds: f64,
}

pub fn kept() -> Vec<Reference> {
    serde_json::from_str(&read(REFERENCE)).unwrap()
}

pub fn kept_fingerprints() -> BTreeMap<String, String> {
    serde_json::from_str(&read(FINGERPRINTS)).unwrap()
}

/// Every card file under `src/cards/`: its print, and its effect's source (the file before
/// its tests, so a change to the tests alone leaves a game current).
fn card_files() -> Vec<(String, String)> {
    let root = format!("{}/src/cards", env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for set in std::fs::read_dir(&root).unwrap().flatten() {
        if !set.path().is_dir() || set.file_name() == "test_only" {
            continue;
        }
        for file in std::fs::read_dir(set.path()).unwrap().flatten() {
            let source = std::fs::read_to_string(file.path()).unwrap();
            let Some(print) = source
                .lines()
                .find_map(|l| l.trim().strip_prefix("print: \""))
                .and_then(|rest| rest.split('"').next())
            else {
                continue;
            };
            let effect = source.split("#[cfg(test)]").next().unwrap_or_default();
            files.push((print.to_string(), effect.to_string()));
        }
    }
    files.sort();
    files
}

/// FNV-1a, 64 bits: stable across runs and platforms (line endings normalised).
fn fnv(text: &str) -> u64 {
    text.replace("\r\n", "\n")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

/// The fingerprint of the card files whose prints the game's record names (either player's
/// cards), with their prints: a card file added, changed or removed changes it.
pub fn fingerprint(record: &Record) -> String {
    let json = record.to_json();
    let used: String = card_files()
        .into_iter()
        .filter(|(print, _)| json.contains(&format!("\"{print}\"")))
        .map(|(print, effect)| format!("{print}\n{effect}\n"))
        .collect();
    format!("{:016x}", fnv(&used))
}
