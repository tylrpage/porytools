//! The dialog questions' test log (`docs/live-import.md`, Tests): questions whose options
//! aren't all cards on the board (prints, copies in your hand, copies among your prizes).

use porytools_solver::game;
use porytools_solver::import::{self, ImportInput, ImportResult};

mod common;
use common::{answer_all, cards, decklist, line_of, read};

const LOG: &str = "tests/fixtures/live/q-dialogs.txt";
const DECK: &str = "tests/fixtures/live/q-dialogs.deck.txt";

fn input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read(DECK)),
        ..Default::default()
    }
}

/// Imports with no stop and no consistency errors; answering every question with the pick
/// the record uses for now leaves none.
fn import_ok(log: &str, input: &ImportInput) -> ImportResult {
    let cards = cards();
    let r = import::import(log, &cards, input);
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    let mut answered = input.clone();
    answered.answers = answer_all(&r);
    let done = import::import(log, &cards, &answered);
    assert_eq!(done.stop, None);
    assert!(done.questions.is_empty(), "{:?}", done.questions);
    r
}

/// The questions as (log line, prompt, number of options).
fn asked(r: &ImportResult) -> Vec<(usize, &str, usize)> {
    r.questions
        .iter()
        .map(|q| (q.key.line, q.prompt.as_str(), q.options.len()))
        .collect()
}

#[test]
fn asks_the_dialog_questions() {
    let log = read(LOG);
    let r = import_ok(&log, &input());
    let at = |text| line_of(&log, text, 0);
    assert_eq!(
        asked(&r),
        vec![
            // Your list has one Riolu of each print: which one was in the opening hand.
            (
                at("Player drew 7 cards for the opening hand."),
                "Which Riolu was it?",
                2
            ),
            // Five Charcadet prints; Knocked Out by 70 damage, so one of the three with
            // 70 HP.
            (
                at("Opponent played Charcadet to the Active Spot."),
                "Which Charcadet was it?",
                3
            ),
            // Both Riolu in your hand, one of each print: which went to the Bench.
            (
                at("Player played Riolu to the Bench."),
                "Which Riolu went to the Bench?",
                2
            ),
            // The Grookey prize you took: the log names the card, not which print.
            (
                at("Grookey was added to Player's hand."),
                "Which Grookey was it?",
                2
            ),
        ]
    );
}

#[test]
fn the_prize_question_has_unknown_prizes() {
    let log = read(LOG);
    let q = import::prize_question(&log, &cards(), &input());
    assert_eq!(q.taken.len(), 1, "{:?}", q.taken);
    // The other Grookey could be prized, and nothing seen in play can be.
    let count = |p: &str| q.options.iter().find(|(o, _)| o == p).map_or(0, |(_, n)| *n);
    assert_eq!(count("MEP-52"), 1, "{:?}", q.options);
    assert_eq!(count("MEG-75"), 1, "two Solrock in the list, one in play");
    assert_eq!(count("PRE-50") + count("MEG-76"), 0, "both Riolu were seen");
}

#[test]
fn a_filled_in_prize_asks_which_copy_was_taken() {
    // With the list's other Grookey filled in, two different Grookey were prizes: which one
    // you took is a question among the prizes (a dialog of copies).
    let log = read(LOG);
    let mut input = input();
    input.prizes = vec!["MEP-52".into()];
    let r = import_ok(&log, &input);
    let last = r.questions.last().expect("questions");
    assert_eq!(
        last.key.line,
        line_of(&log, "Grookey was added to Player's hand.", 0)
    );
    assert_eq!(last.prompt, "Which Grookey prize was it?");
    assert_eq!(last.options.len(), 2);
    assert_eq!(r.questions.len(), 4, "{:?}", asked(&r));
}

#[test]
fn a_taken_prize_with_two_prints_is_asked() {
    let log = read(LOG);
    let r = import_ok(&log, &input());
    let line = line_of(&log, "Grookey was added to Player's hand.", 0);
    let q = r.questions.iter().find(|q| q.key.line == line).expect("asked");
    assert_eq!(q.prompt, "Which Grookey was it?");
    assert_eq!(q.options.len(), 2);
}

