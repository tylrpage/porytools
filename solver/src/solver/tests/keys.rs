//! Position keys (ticket M6 10): equal keys give equal legal commands. Over many positions
//! reached in play: seeded random lines through your turns of real Live games (and the tiny
//! deck), every position where you have a command keyed, and the legal commands of positions
//! with the same key compared, each command by its class (which copy of a card it names
//! doesn't matter) with its verdict.

use std::collections::HashMap;

use crate::card_data::Cards;
use crate::cards::testing::*;
use crate::engine::{Command, Pause, Pick, Rng, Session};
use crate::game::{self, ActionKind, Record};
use crate::import::{self, Answer, ImportInput};

use super::super::key::{Key, Keys};
use super::super::pick_sets;
use super::{TINY_HAND, tiny_deck};

fn read(path: &str) -> String {
    let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A decklist in Limitless text ("3 Grookey TWM 14").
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

fn import_log(cards: &Cards, name: &str) -> Record {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let mut input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, cards, &input);
    input.answers = r
        .questions
        .iter()
        .map(|q| Answer {
            key: q.key.clone(),
            pick: q.current.clone(),
        })
        .collect();
    import::import(&log, cards, &input).record
}

/// Each position's legal commands, by class, with their verdicts, sorted.
type Legal = Vec<(Key, bool)>;

struct Seen<'k> {
    keys: Keys<'k>,
    by_key: HashMap<Key, (Legal, String)>,
    /// Positions whose key had been seen before, reached by another line.
    again: usize,
}

impl Seen<'_> {
    fn note(&mut self, s: &Session, player: u8, line: &str) {
        let Some(key) = self.keys.position(s, player) else {
            return;
        };
        let state = s.state();
        let table = self.keys.table(s);
        let mut legal: Legal = s
            .legal_commands()
            .iter()
            .map(|(c, verdict)| (self.keys.command(state, &table, c), verdict.is_ok()))
            .collect();
        legal.sort();
        match self.by_key.get(&key) {
            Some((before, first)) => {
                if first != line {
                    self.again += 1;
                }
                assert_eq!(
                    &legal, before,
                    "equal keys, different legal commands:\n  {first}\n  {line}"
                );
            }
            None => {
                self.by_key.insert(key, (legal, line.to_string()));
            }
        }
    }
}

/// A seeded random line through the rest of the turn from `s`, keying every position where
/// the turn player has a command.
fn walk(seen: &mut Seen, mut s: Session, rng: &mut Rng, name: &str) {
    let Pause::Commands(player) = *s.pause() else {
        return;
    };
    let turn = s.state().turn;
    let mut line = format!("{name}, turn {turn}:");
    for _ in 0..12 {
        if s.state().turn != turn {
            return;
        }
        match s.pause().clone() {
            Pause::Commands(p) if p == player => {
                seen.note(&s, player, &line);
                let legal: Vec<Command> = s
                    .legal_commands()
                    .into_iter()
                    .filter(|(c, v)| v.is_ok() && !matches!(c, Command::EndTurn | Command::Attack { .. }))
                    .map(|(c, _)| c)
                    .collect();
                if legal.is_empty() {
                    return;
                }
                let command = legal[rng.below(legal.len())].clone();
                line.push_str(&format!(" {command:?}"));
                s.submit(command).unwrap();
            }
            Pause::Choice(choice) if choice.player == player => {
                let sets: Vec<Vec<Pick>> = pick_sets(&choice.options, choice.min, choice.max);
                if sets.is_empty() {
                    return;
                }
                let picks = sets[rng.below(sets.len())].clone();
                line.push_str(&format!(" {picks:?}"));
                s.answer(&picks).unwrap();
            }
            Pause::Chance(_) => {
                s.roll().unwrap();
                line.push_str(" (rolled)");
            }
            _ => return,
        }
    }
}

const GAMES: [&str; 6] = [
    "mlucario-ceruledge",
    "alakazam-dragapult",
    "alakazam-gengar",
    "alakazam-mirror",
    "alakazam-mlucario",
    "alakazam-hydrapple",
];

#[test]
fn equal_keys_give_equal_legal_commands() {
    let cards = cards();
    let mut seen = Seen {
        keys: Keys::new(cards),
        by_key: HashMap::new(),
        again: 0,
    };
    let mut rng = Rng::new(10);
    for name in GAMES {
        let record = import_log(cards, name);
        for (i, node) in record.nodes.iter().enumerate() {
            if !matches!(node.action.kind, ActionKind::StartTurn { player: 0 }) {
                continue;
            }
            let Ok(s) = Session::at(cards, record.clone(), Some(i), None, 1) else {
                continue;
            };
            for _ in 0..40 {
                walk(&mut seen, s.clone(), &mut rng, name);
            }
        }
    }
    // The tiny deck, before and after the draw for turn, seen by you.
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &super::PRIZES_A, super::FIGHTING);
    let seen_by_you = game::project(s.record(), 0).unwrap();
    let draw = seen_by_you.nodes.len() - 1;
    let s = Session::at(cards, seen_by_you, Some(draw), s.passive(), 1).unwrap();
    for _ in 0..400 {
        walk(&mut seen, s.clone(), &mut rng, "tiny deck");
    }
    // Enough positions met again by other lines for the test to mean something (2,579 to
    // 2,707 over seeds 0 to 4, 7 and 10, M6 26; 1,762 to 1,887 once the walks could also play
    // Strange Timepiece and Dawn, 2026-12-05).
    assert!(seen.again > 1500, "only {} positions met again", seen.again);
}
