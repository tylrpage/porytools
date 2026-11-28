//! A hand-written Live log asking board picks about the opponent's Pokémon
//! (`docs/live-import.md`, Tests): three N's Darumaka on the Bench that come to differ by
//! their Energy, so which got an Energy, which evolved and which was switched in are asked.

use porytools_solver::game;
use porytools_solver::import::{self, ImportInput};

mod common;
use common::{answer_all, cards, decklist, line_of, read};

const LOG: &str = "tests/fixtures/live/q-board-opponent.txt";
const DECK: &str = "tests/fixtures/live/q-board-opponent.deck.txt";

#[test]
fn asks_the_opponents_board_picks() {
    let log = read(LOG);
    let cards = cards();
    let mut input = ImportInput {
        decklist: decklist(&read(DECK)),
        ..Default::default()
    };
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    let asked: Vec<_> = r
        .questions
        .iter()
        .map(|q| (q.prompt.as_str(), q.options.len(), q.key.line))
        .collect();
    let attach = "Opponent attached Basic Fire Energy to N's Darumaka on the Bench.";
    assert_eq!(
        asked,
        vec![
            // Turn 2: one Darumaka already has an Energy, two don't.
            (
                "Which N's Darumaka got the Basic Fire Energy?",
                2,
                line_of(&log, attach, 1)
            ),
            (
                "Which N's Darumaka evolved into N's Darmanitan?",
                2,
                line_of(
                    &log,
                    "Opponent evolved N's Darumaka to N's Darmanitan on the Bench.",
                    0
                )
            ),
            (
                "Which N's Darumaka was switched in?",
                2,
                line_of(&log, "Opponent played Switch.", 0)
            ),
        ]
    );
    input.answers = answer_all(&r);
    let done = import::import(&log, &cards, &input);
    assert_eq!(done.stop, None);
    assert!(done.questions.is_empty(), "{:?}", done.questions);
    assert!(game::check(&done.record).is_empty());
}
