//! Draws from your unknown deck after your first deck search, on a real Live import (ticket
//! M6 01): with prizes the log never names, the draw's pool is the decklist less the cards
//! seen, each copy equally likely; the unnamed prizes count as in the deck. Through the
//! engine's seam (a record node gives the draw's chance) and the knowledge query, the one
//! source of what you knew.

use porytools_solver::engine::{ChanceKind, Outcome, Pause, Session};
use porytools_solver::game::{self, ActionKind, Record};
use porytools_solver::import::{self, ImportInput};

mod common;
use common::{answer_all, cards, decklist, read};

/// mlucario-ceruledge imported with the prize question skipped: the log names the 4 prizes
/// you took, never the other 2.
fn import_skipping_prizes(cards: &porytools_solver::card_data::Cards) -> Record {
    let name = "mlucario-ceruledge";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let mut input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, cards, &input);
    input.answers = answer_all(&r);
    let r = import::import(&log, cards, &input);
    assert_eq!(r.stop, None);
    r.record
}

#[test]
fn after_the_first_search_with_unnamed_prizes_the_draw_is_from_the_decklist_less_cards_seen() {
    let cards = cards();
    let record = import_skipping_prizes(&cards);
    // Your first deck search is an Ultra Ball on your turn 1; your turn 2's draw comes next.
    let end = game::fold(&record, record.main_line_end()).unwrap();
    let search = (0..record.nodes.len())
        .find(|&i| match record.nodes[i].action.kind {
            ActionKind::PlayCard { player: 0, card } => end
                .print_of(card)
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == "Ultra Ball"),
            _ => false,
        })
        .unwrap();
    let draw = (search..record.nodes.len())
        .find(|&i| matches!(record.nodes[i].action.kind, ActionKind::StartTurn { player: 0 }))
        .unwrap();
    let before = Some(draw - 1);

    let s = Session::at(&cards, record.clone(), before, None, 1).unwrap();
    let Pause::Chance(chance) = s.pause() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(chance.kind, ChanceKind::Cards { player: 0, count: 1 });

    // The pool is what you knew was in your deck or among the 2 unnamed prizes.
    let k = game::knowledge(&record, before, 0).unwrap();
    let own = k.players[0].own_deck.as_ref().unwrap();
    assert_eq!(own.unnamed_prizes, 2);
    assert_eq!(chance.pool, own.known_in_deck);
    let deck = game::fold(&record, before).unwrap().players[0].deck.count;
    let size: u32 = chance.pool.iter().map(|(_, n)| n).sum();
    assert_eq!(size, deck + 2);
    // Each copy equally likely.
    for (print, n) in &chance.pool {
        let p = chance.probability(&Outcome::Cards(vec![print.clone()]));
        assert!((p - *n as f64 / size as f64).abs() < 1e-12, "{print}: {p}");
    }
}
