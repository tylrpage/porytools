//! Draws from your unknown deck after your first deck search, on a real Live import (ticket
//! M6 01): with prizes the log never names, the draw's pool is the decklist less the cards
//! seen, each copy equally likely; the unnamed prizes count as in the deck. Through the
//! engine's seam (a record node gives the draw's chance) and the knowledge query, the one
//! source of what you knew.
//!
//! Before your first deck search, the record names the prizes you took later, which you
//! didn't know: on the record as you knew it (`game::as_they_knew_it`, what the solver
//! searches) they're face down, so draws and the search's Prizes chance come from Not seen
//! yet; on the record as imported, a search's chance is over the prizes it doesn't name.

use porytools_solver::engine::{ChanceKind, Command, Outcome, Pause, Session};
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

/// The node before you first play `first_search` in a real game (your first deck search),
/// and the command that plays `play` from your hand there.
fn before_first_search(
    cards: &porytools_solver::card_data::Cards,
    game_name: &str,
    first_search: &str,
    play: &str,
) -> (Record, usize, Command) {
    let record = common::solver::import_log(cards, game_name);
    let end = game::fold(&record, record.main_line_end()).unwrap();
    let named = |card, name: &str| {
        end.print_of(card)
            .and_then(|p| cards.of_print(p))
            .is_some_and(|c| c.name == name)
    };
    let search = (0..record.nodes.len())
        .find(|&i| match record.nodes[i].action.kind {
            ActionKind::PlayCard { player: 0, card } => named(card, first_search),
            _ => false,
        })
        .unwrap();
    let node = search - 1;
    let state = game::fold(&record, Some(node)).unwrap();
    let card = *state.players[0].hand.iter().find(|&&id| named(id, play)).unwrap();
    (record, node, Command::PlayCard { card })
}

/// The prizes the record names at the node (a Live import fills in the ones you took later).
fn named_prizes(record: &Record, node: usize) -> Vec<String> {
    let state = game::fold(record, Some(node)).unwrap();
    state.players[0]
        .prizes
        .iter()
        .filter_map(|&id| state.print_of(id).map(str::to_string))
        .collect()
}

/// On the record as you knew it at the node, the search's Prizes chance: all 6 prizes face
/// down (none taken yet), over Not seen yet; each outcome's deck is Known in your deck plus
/// Not seen yet less the prizes.
fn assert_prizes_chance_as_you_knew_it(game_name: &str, first_search: &str, play: &str, named: usize) {
    let cards = cards();
    let (record, node, play) = before_first_search(&cards, game_name, first_search, play);
    assert_eq!(named_prizes(&record, node).len(), named);
    let k = game::knowledge(&record, Some(node), 0).unwrap();
    let own = k.players[0].own_deck.clone().unwrap();
    assert!(!own.not_seen_yet.is_empty());

    let knew = game::as_they_knew_it(&record, Some(node), 0).unwrap();
    assert!(named_prizes(&knew, node).is_empty());
    let mut s = Session::at(&cards, knew, Some(node), None, 1).unwrap();
    s.submit(play).unwrap();
    let chance = match s.pause() {
        Pause::Chance(chance) => chance.clone(),
        pause => panic!("{pause:?}"),
    };
    assert_eq!(chance.kind, ChanceKind::Prizes { player: 0, count: 6 });
    assert_eq!(chance.pool, own.not_seen_yet);

    let outcomes = chance.outcomes();
    let few = outcomes.iter().take(30).chain(outcomes.iter().rev().take(30));
    for (outcome, _) in few {
        let mut next = s.clone();
        next.call(outcome.clone()).unwrap();
        let Outcome::Cards(prized) = outcome else {
            unreachable!()
        };
        let mut deck = own.known_in_deck.clone();
        for (print, n) in &own.not_seen_yet {
            let left = n - prized.iter().filter(|p| *p == print).count() as u32;
            match deck.iter_mut().find(|(p, _)| p == print) {
                Some(entry) => entry.1 += left,
                None => deck.push((print.clone(), left)),
            }
        }
        deck.retain(|(_, n)| *n > 0);
        deck.sort();
        let mut looked = next.state().players[0]
            .deck
            .contents
            .clone()
            .expect("the deck looked at");
        looked.sort();
        assert_eq!(looked, deck, "{prized:?}");
    }
}

#[test]
fn as_you_knew_it_before_the_first_search_its_prizes_chance_is_over_not_seen_yet_though_the_log_names_some_prizes()
 {
    // alakazam-mlucario: you took 3 prizes, so the record names those 3. Your turn 1's Poké
    // Pad is your first deck search.
    assert_prizes_chance_as_you_knew_it("alakazam-mlucario", "Poké Pad", "Poké Pad", 3);
}

#[test]
fn as_you_knew_it_before_the_first_search_its_prizes_chance_is_over_not_seen_yet_though_the_log_names_every_prize()
 {
    // alakazam-dragapult: you took all 6 prizes, so the record names them all. Your turn 1's
    // Hilda is your first deck search; you could have played Buddy-Buddy Poffin before it.
    assert_prizes_chance_as_you_knew_it("alakazam-dragapult", "Hilda", "Buddy-Buddy Poffin", 6);
}

#[test]
fn on_the_record_a_first_search_with_some_prizes_named_is_a_chance_over_the_others() {
    // alakazam-mlucario, as imported: the record names 3 of your prizes. The other 3 are
    // among Not seen yet less those 3, and any of their outcomes leads to the search.
    let cards = cards();
    let (record, node, play) = before_first_search(&cards, "alakazam-mlucario", "Poké Pad", "Poké Pad");
    let named = named_prizes(&record, node);
    assert_eq!(named.len(), 3);
    let k = game::knowledge(&record, Some(node), 0).unwrap();
    let mut pool = k.players[0].own_deck.clone().unwrap().not_seen_yet;
    for print in &named {
        pool.iter_mut().find(|(p, _)| p == print).unwrap().1 -= 1;
    }
    pool.retain(|(_, n)| *n > 0);

    let mut s = Session::at(&cards, record.clone(), Some(node), None, 1).unwrap();
    s.submit(play).unwrap();
    let chance = match s.pause() {
        Pause::Chance(chance) => chance.clone(),
        pause => panic!("{pause:?}"),
    };
    assert_eq!(chance.kind, ChanceKind::Prizes { player: 0, count: 3 });
    assert_eq!(chance.pool, pool);
    for (outcome, _) in chance.outcomes() {
        let mut next = s.clone();
        next.call(outcome.clone()).unwrap();
        assert!(
            matches!(next.pause(), Pause::Choice(_)),
            "{outcome:?}: {:?}",
            next.pause()
        );
    }
}

#[test]
fn as_you_knew_it_before_the_first_search_the_draw_is_from_what_you_knew_though_the_log_names_every_prize() {
    // alakazam-dragapult: the record names all 6 prizes, so it knows the deck's contents; you
    // didn't. Your turn 1's draw comes before your first deck search.
    let cards = cards();
    let record = common::solver::import_log(&cards, "alakazam-dragapult");
    let draw = (0..record.nodes.len())
        .find(|&i| matches!(record.nodes[i].action.kind, ActionKind::StartTurn { player: 0 }))
        .unwrap();
    let before = Some(draw - 1);
    let knew = game::as_they_knew_it(&record, before, 0).unwrap();
    // Your prizes face down, as you knew them, and the same knowledge.
    let state = game::fold(&knew, before).unwrap();
    assert!(
        state.players[0]
            .prizes
            .iter()
            .all(|&id| state.print_of(id).is_none())
    );
    assert_eq!(state.players[0].deck.contents, None);
    assert_eq!(
        game::knowledge(&knew, before, 0).unwrap().players[0].own_deck,
        game::knowledge(&record, before, 0).unwrap().players[0].own_deck
    );
    let s = Session::at(&cards, knew, before, None, 1).unwrap();
    let Pause::Chance(chance) = s.pause() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(chance.kind, ChanceKind::Cards { player: 0, count: 1 });

    let k = game::knowledge(&record, before, 0).unwrap();
    let own = k.players[0].own_deck.as_ref().unwrap();
    assert!(!own.not_seen_yet.is_empty());
    let unknown = chance.unknown.as_ref().expect("a deck you didn't know");
    assert_eq!(unknown.prizes, own.split_prizes);
    // The pool is every card in your deck or prizes.
    let size: u32 = chance.pool.iter().map(|(_, n)| n).sum();
    let in_deck_or_prizes: u32 = own
        .known_in_deck
        .iter()
        .chain(&own.not_seen_yet)
        .map(|(_, n)| n)
        .sum();
    assert_eq!(size, in_deck_or_prizes);
    let deck = game::fold(&record, before).unwrap().players[0].deck.count;
    assert_eq!(size, deck + 6);
    // Any of them can be drawn, a prize the record names included.
    for (outcome, _) in chance.outcomes() {
        let mut next = s.clone();
        next.call(outcome.clone()).unwrap();
        assert_eq!(next.pause(), &Pause::Commands(0), "{outcome:?}");
    }
}
