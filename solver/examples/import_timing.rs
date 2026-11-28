//! Times the Live import on the fixture logs, walking the import flow the page does (the
//! opponent's prints, the questions, the prizes), each answered with its first or current
//! option: `cargo run --release --example import_timing [name|all] [dump]`. With `dump`, prints
//! every result as JSON, to check that a speedup changes nothing.

use porytools_solver::card_data::Cards;
use porytools_solver::import::{self, Answer, ImportInput, PlayedPrints};
use std::time::Instant;

fn read(p: &str) -> String {
    std::fs::read_to_string(format!("{}/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn decklist(text: &str) -> Vec<(String, u32)> {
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

fn main() {
    let cards = Cards::from_json(&read("../web/public/data/cards.json")).unwrap();
    let only = std::env::args().nth(1);
    let dump = std::env::args().nth(2).is_some();
    let names = [
        "mlucario-ceruledge",
        "flead-nszoro",
        "q-board-opponent",
        "q-board-you",
        "q-dialogs",
    ];
    for name in names {
        if only.as_deref().is_some_and(|o| o != name && o != "all") {
            continue;
        }
        let log = read(&format!("tests/fixtures/live/{name}.txt"));
        let deck = decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt")));
        let mut input = ImportInput {
            decklist: deck,
            ..Default::default()
        };
        // The prize question with nothing answered yet: the worst case.
        let t = Instant::now();
        let q = import::prize_question(&log, &cards, &input);
        eprintln!("{name} prize_question, nothing answered: {:?}", t.elapsed());
        if dump {
            println!("{}", serde_json::to_string(&q).unwrap());
        }
        // The prints and the questions, one at a time, as the page asks them.
        for step in 0.. {
            let t = Instant::now();
            let r = import::import(&log, &cards, &input);
            eprintln!(
                "{name} import {step}: {:?} ({} prints, {} questions)",
                t.elapsed(),
                r.prints.len(),
                r.questions.len()
            );
            if dump {
                println!("{}", serde_json::to_string(&r).unwrap());
            }
            if let Some(p) = r.prints.first() {
                input.played.push(PlayedPrints {
                    name: p.name.clone(),
                    prints: p.options.iter().take(1 + step % 2).cloned().collect(),
                });
            } else if let Some(q) = r.questions.first() {
                input.answers.push(Answer {
                    key: q.key.clone(),
                    pick: q.options.last().unwrap().clone(),
                });
            } else {
                break;
            }
        }
        // Then the prizes, one at a time.
        for step in 0..3 {
            let t = Instant::now();
            let q = import::prize_question(&log, &cards, &input);
            eprintln!("{name} prize_question {step}: {:?}", t.elapsed());
            if dump {
                println!("{}", serde_json::to_string(&q).unwrap());
            }
            let Some((p, _)) = q.options.first() else { break };
            input.prizes.push(p.clone());
        }
    }
}
