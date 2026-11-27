//! The dialog questions' test log (`docs/live-import.md`, Tests): questions whose options
//! aren't all cards on the board (prints, the opponent's prints up front, copies in your
//! hand).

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
            // The Benched one: nothing rules any print out.
            (
                at("Opponent played Charcadet to the Bench."),
                "Which Charcadet was it?",
                5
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
    // Two Charcadet with print questions: asked up front which prints the opponent played,
    // with every print that fits a copy.
    let prompts: Vec<_> = r
        .prints
        .iter()
        .map(|p| (p.prompt.as_str(), p.options.len()))
        .collect();
    assert_eq!(
        prompts,
        vec![("Which Charcadet prints did the opponent play?", 5)]
    );
}

#[test]
fn picking_several_prints_keeps_only_those() {
    // With two picked, the Active copy (one of the 70 HP prints) and the Benched one are
    // each asked between them, where they fit.
    let log = read(LOG);
    let cards = cards();
    let first = import::import(&log, &cards, &input());
    let active = first.questions[1].options.clone();
    let wide: Vec<_> = first.prints[0]
        .options
        .iter()
        .map(|p| import::Pick::Print(p.clone()))
        .filter(|p| !active.contains(p))
        .collect();
    let mut input = input();
    let picked = [active[0].clone(), wide[0].clone()];
    input.played = vec![import::PlayedPrints {
        name: "Charcadet".into(),
        prints: picked
            .iter()
            .map(|p| match p {
                import::Pick::Print(p) => p.clone(),
                import::Pick::Instance(_) => unreachable!(),
            })
            .collect(),
    }];
    let r = import_ok(&log, &input);
    assert!(r.prints.is_empty());
    let charcadet: Vec<_> = r
        .questions
        .iter()
        .filter(|q| q.prompt == "Which Charcadet was it?")
        .map(|q| q.options.clone())
        .collect();
    // The Active one could only be the 70 HP print: settled. The Benched one: either.
    assert_eq!(charcadet, vec![picked.to_vec()]);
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
fn a_filled_in_prize_is_one_you_didnt_take() {
    // You fill in prizes knowing what you took (the prize question comes last): with the
    // list's other Grookey filled in, the one you took was TWM-14, so it isn't asked.
    let log = read(LOG);
    let mut input = input();
    input.prizes = vec!["MEP-52".into()];
    let r = import_ok(&log, &input);
    assert_eq!(r.questions.len(), 4, "{:?}", asked(&r));
    assert!(r.questions.iter().all(|q| !q.prompt.contains("Grookey")));
    let end = game::fold(&r.record, r.record.main_line_end()).unwrap();
    let hand: Vec<_> = end.players[0]
        .hand
        .iter()
        .filter_map(|id| end.cards[id].card.as_deref())
        .collect();
    assert!(hand.contains(&"TWM-14"), "{hand:?}");
}

#[test]
fn one_charcadet_copy_gets_no_prints_question() {
    // A prints question is only for a name with two or more copies to ask about: without
    // the Benched Charcadet, its print question is enough.
    let log = read(LOG).replace("Opponent played Charcadet to the Bench.\n", "");
    let r = import_ok(&log, &input());
    assert!(r.prints.is_empty(), "{:?}", r.prints);
    assert_eq!(
        r.questions
            .iter()
            .filter(|q| q.prompt == "Which Charcadet was it?")
            .count(),
        1
    );
}

#[test]
fn prints_that_dont_fit_stop_the_import_and_say_so() {
    // Knocked Out by 70 damage: a Charcadet print with more HP can't be the only one.
    let log = read(LOG);
    let cards = cards();
    let r = import::import(&log, &cards, &input());
    let q = r
        .questions
        .iter()
        .find(|q| q.prompt == "Which Charcadet was it?")
        .expect("asked");
    let wrong = cards
        .named("Charcadet")
        .into_iter()
        .map(|c| c.id.clone())
        .find(|id| !q.options.contains(&import::Pick::Print(id.clone())))
        .expect("a print with more HP");
    let mut input = input();
    input.played = vec![import::PlayedPrints {
        name: "Charcadet".into(),
        prints: vec![wrong],
    }];
    let stop = import::import(&log, &cards, &input).stop.expect("stopped");
    assert!(stop.message.contains("Charcadet prints you picked"), "{stop:?}");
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
