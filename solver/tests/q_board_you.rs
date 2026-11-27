//! Board picks about your Pokémon (`docs/live-import.md`, Tests): which Riolu got an
//! Energy, which evolved, which Lunatone used its Ability, which became Active after a
//! retreat. The first two are a dependent pair.

use porytools_solver::game;
use porytools_solver::import::{self, Answer, ImportInput, ImportResult};

mod common;
use common::{answer_all, cards, decklist, line_of, read};

const LOG: &str = "tests/fixtures/live/q-board-you.txt";
const DECK: &str = "tests/fixtures/live/q-board-you.deck.txt";

fn input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read(DECK)),
        ..Default::default()
    }
}

fn run(log: &str, input: &ImportInput) -> ImportResult {
    let r = import::import(log, &cards(), input);
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    r
}

/// (prompt, number of options, log line) of each open question.
fn shape(r: &ImportResult) -> Vec<(String, usize, usize)> {
    r.questions
        .iter()
        .map(|q| (q.prompt.clone(), q.options.len(), q.key.line))
        .collect()
}

#[test]
fn asks_the_board_picks() {
    let log = read(LOG);
    let mut input = input();
    let r = run(&log, &input);
    let attach = line_of(&log, "Player attached Basic Fighting Energy to Riolu on the Bench.", 1);
    let evolve = line_of(&log, "Player evolved Riolu to Mega Lucario ex on the Bench.", 0);
    let ability = line_of(&log, "Player's Lunatone used Lunar Cycle.", 0);
    let promote = line_of(&log, "Player's Lunatone is now in the Active Spot.", 0);
    assert_eq!(
        shape(&r),
        vec![
            ("Which Riolu got the Basic Fighting Energy?".into(), 2, attach),
            ("Which Riolu evolved into Mega Lucario ex?".into(), 2, evolve),
            ("Which Lunatone used Lunar Cycle?".into(), 2, ability),
            ("Which Lunatone became the Active Pokémon?".into(), 2, promote),
        ]
    );
    // Every option is a Pokémon on the board.
    for q in &r.questions {
        let state = game::fold(&r.record, Some(q.node - 1)).unwrap();
        for o in &q.options {
            let import::Pick::Instance(id) = o else { panic!("{q:?}") };
            let ps = &state.players[0];
            assert!(
                ps.active.iter().chain(&ps.bench).any(|p| p.stack[0] == *id),
                "{q:?}"
            );
        }
    }
    input.answers = answer_all(&r);
    let done = run(&log, &input);
    assert!(done.questions.is_empty(), "{:?}", done.questions);
}

#[test]
fn changing_an_earlier_answer_changes_the_later_questions() {
    // Energy on the Riolu that already had one: the two Riolu differ, so which evolved is
    // asked. On the bare one: both have one Energy, the same Pokémon, so it isn't.
    let log = read(LOG);
    let mut input = input();
    let first = run(&log, &input);
    input.answers = answer_all(&first);
    let attach = &first.questions[0];
    let other = attach
        .options
        .iter()
        .find(|o| **o != attach.current)
        .unwrap()
        .clone();
    input.answers[0] = Answer {
        key: attach.key.clone(),
        pick: other,
    };
    let r = run(&log, &input);
    // The evolve question is gone; the Lunatone answers still fit and are kept.
    assert!(r.questions.is_empty(), "{:?}", shape(&r));
    // Without the later answers, only the Lunatone questions are left.
    input.answers.truncate(1);
    let r = run(&log, &input);
    let prompts: Vec<_> = r.questions.iter().map(|q| q.prompt.as_str()).collect();
    assert_eq!(
        prompts,
        vec!["Which Lunatone used Lunar Cycle?", "Which Lunatone became the Active Pokémon?"]
    );
}
