//! A search of the whole deck finds its known top and bottom cards (ticket M6a 21,
//! `docs/engine.md`, "Unknown prizes"): every whole-deck search ends with a shuffle, so they
//! rejoin the pool when the player looks at the deck, prints counted. Through the engine's
//! seam: a record node plus a command gives the search's chance and choice.

use crate::cards::testing::*;
use crate::engine::{ChanceKind, ChoiceKind, Command, Outcome, Pause, Pick, Session};
use crate::game::Id;
use crate::game::action::{ChangeKind, DeckPos};

const HILDA: &str = "WHT-84";
const MAKUHITA: &str = "MEG-72"; // Basic
const HARIYAMA: &str = "MEG-73"; // Stage 1
const FIGHTING: &str = "MEE-14";
const PSYCHIC: &str = "MEE-5";

fn on_the_bottom(s: &Session, cards: Vec<Id>) -> Session<'static> {
    with_changes(
        s,
        vec![ChangeKind::ToDeck {
            cards,
            pos: DeckPos::Bottom,
        }],
    )
}

fn choice(s: &Session) -> (ChoiceKind, Vec<Pick>, u32) {
    match s.pause() {
        Pause::Choice(c) => (c.kind, c.options.clone(), c.max),
        pause => panic!("{pause:?}"),
    }
}

fn count_of(options: &[Pick], print: &str) -> usize {
    options
        .iter()
        .filter(|p| **p == Pick::Print(print.into()))
        .count()
}

/// Going second at your turn 1 (Makuhita Active), with your only Psychic Energy put on the
/// bottom of your deck from your hand (as Recon Directive's other card goes).
fn psychic_on_the_bottom() -> Session<'static> {
    let deck = vec![
        (MAKUHITA.into(), 4),
        (HARIYAMA.into(), 4),
        (HILDA.into(), 4),
        (FIGHTING.into(), 47),
        (PSYCHIC.into(), 1),
    ];
    let hand = [MAKUHITA, HILDA, PSYCHIC, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let psychic = in_hand(&s, PSYCHIC);
    on_the_bottom(&s, psychic)
}

/// Plays Hilda and takes no Evolution Pokémon, rolling the first search's Prizes chance.
fn hilda_to_the_energy_search(s: &mut Session) {
    let card = in_hand(s, HILDA)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    while let Pause::Chance(_) = s.pause() {
        s.roll().unwrap();
    }
    s.answer(&[]).unwrap();
}

#[test]
fn after_a_card_goes_on_the_bottom_hildas_energy_search_offers_it() {
    let mut s = psychic_on_the_bottom();
    hilda_to_the_energy_search(&mut s);
    let (kind, options, _) = choice(&s);
    assert_eq!(kind, ChoiceKind::Search);
    assert_eq!(count_of(&options, PSYCHIC), 1);
    s.answer(&[Pick::Print(PSYCHIC.into())]).unwrap();
    assert_eq!(in_hand(&s, PSYCHIC).len(), 1);
    assert_checks(&s);
}

#[test]
fn before_the_first_search_with_unknown_prizes_the_search_offers_the_bottom_card_and_it_cant_be_prized() {
    let mut s = as_you_saw_it(&psychic_on_the_bottom(), 0);
    let card = in_hand(&s, HILDA)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    // The Prizes chance is over the unseen cards only: the Psychic Energy is known to be in
    // the deck.
    let Pause::Chance(prizes) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(prizes.kind, ChanceKind::Prizes { player: 0, count: 6 });
    assert!(!prizes.pool.iter().any(|(p, _)| p == PSYCHIC), "{prizes:?}");
    s.call(Outcome::Cards(prints(&[FIGHTING; 6]))).unwrap();
    s.answer(&[]).unwrap();
    let (_, options, _) = choice(&s);
    assert_eq!(count_of(&options, PSYCHIC), 1);
    s.answer(&[Pick::Print(PSYCHIC.into())]).unwrap();
    assert_eq!(in_hand(&s, PSYCHIC).len(), 1);
    assert_checks(&s);
}

#[test]
fn with_only_known_cards_left_in_the_deck_a_search_has_no_chance_step() {
    // 14 cards: 7 in hand, 6 prizes and the draw for turn leave the pool empty.
    let deck = vec![
        (MAKUHITA.into(), 2),
        (HARIYAMA.into(), 2),
        (HILDA.into(), 1),
        (FIGHTING.into(), 7),
        (PSYCHIC.into(), 2),
    ];
    let hand = [MAKUHITA, HILDA, HARIYAMA, PSYCHIC, FIGHTING, FIGHTING, FIGHTING];
    let prizes = [MAKUHITA, HARIYAMA, PSYCHIC, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    assert_eq!(s.state().players[0].deck.size(), 0);
    let mut put = in_hand(&s, HARIYAMA);
    put.extend(in_hand(&s, PSYCHIC));
    let s = on_the_bottom(&s, put);
    // Your view, prizes not filled in, before your first search.
    let mut s = as_you_saw_it(&s, 0);

    let card = in_hand(&s, HILDA)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let (_, options, _) = choice(&s);
    assert_eq!(options, vec![Pick::Print(HARIYAMA.into())]);
    s.answer(&[Pick::Print(HARIYAMA.into())]).unwrap();
    let (_, options, _) = choice(&s);
    assert_eq!(options, vec![Pick::Print(PSYCHIC.into())]);
    s.answer(&[Pick::Print(PSYCHIC.into())]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(s.state().players[0].deck.size(), 0);
    assert_checks(&s);
}

#[test]
fn a_search_and_a_later_draw_count_the_rejoined_bottom_cards_beside_the_unnamed_prizes() {
    use one_card_left_prints::{FIGHTING, HILDA, PSYCHIC};
    // 1 card in the pool; unseen: Budew, Dreepy, Hariyama, Psychic and 3 Fighting (the 6
    // unnamed prizes and the pool card). Then 2 Fighting from the hand go on the bottom.
    let s = one_card_left();
    let two = in_hand(&s, FIGHTING)[..2].to_vec();
    let mut s = on_the_bottom(&s, two);
    assert_eq!(s.state().players[0].deck.size(), 3);

    let card = in_hand(&s, HILDA)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    s.answer(&[]).unwrap();
    // The Energy search: the 3 unseen Fighting and the 2 from the bottom, and the Psychic.
    let (_, options, max) = choice(&s);
    assert_eq!(
        (count_of(&options, FIGHTING), count_of(&options, PSYCHIC)),
        (5, 1)
    );
    assert_eq!(max, 1);
    s.answer(&[Pick::Print(FIGHTING.into())]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(s.state().players[0].deck.count, 2);
    assert_checks(&s);

    // The draw for your next turn: 4 Fighting among the 8 cards that count as your deck (2
    // in it and the 6 unnamed prizes).
    s.submit(Command::EndTurn).unwrap();
    let Pause::Chance(draw) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    let total: u32 = draw.pool.iter().map(|(_, n)| n).sum();
    let fighting = draw.pool.iter().find(|(p, _)| p == FIGHTING).map(|(_, n)| *n);
    assert_eq!((total, fighting), (8, Some(4)), "{draw:?}");
    assert!((draw.probability(&Outcome::Cards(prints(&[FIGHTING]))) - 0.5).abs() < 1e-12);
}
