//! Inert cards (ticket M6 19): for a goal that reads only the hand, once nothing can shuffle
//! the hand into the deck, cards that can't change the goal except as "some card" are one
//! class (per what searches can tell apart). The plain search is the reference: the same odds
//! with the class on and off, and a smaller search with it on. Cards that look inert but
//! aren't (a Pokémon whose play fires a trigger, a card a search or Night Stretcher can take
//! back from the discard pile) stay out of it.

use crate::cards::testing::{self, your_turn_1_going_second};
use crate::engine::{Command, Pause, Pick, Session};
use crate::game::record::Contents;

use super::super::SearchStats;
use super::*;

pub(super) const SWITCH: &str = "MEG-130"; // Item with a card file: switch your Active
pub(super) const MEOWTH_EX: &str = "POR-62"; // Basic, Rule Box; benched from the hand: search a Supporter
const NIGHT_STRETCHER: &str = "SFA-61"; // Item: a Pokémon or Basic Energy from the discard pile
pub(super) const LUNATONE: &str = "MEG-74"; // with Solrock in play, discard a Basic Fighting Energy: draw 3
pub(super) const SOLROCK: &str = "MEG-75"; // Basic, no Ability
pub(super) const PSYCHIC: &str = "MEE-5"; // Basic Energy
/// A vanilla Stage 1 (no Ability, no attack text) whose Basic isn't in the deck.
const MEDICHAM: &str = "TEF-83";

pub(super) fn contents(list: &[(&str, u32)]) -> Contents {
    list.iter().map(|(p, n)| (p.to_string(), *n)).collect()
}

/// Plays the card from the hand, answering each choice with its first allowed answer (a
/// search with nothing, when it may find nothing) and rolling each chance, back to your
/// commands. Your first deck search: after it, what you know of your deck is the table.
pub(super) fn play_first(s: &mut Session, print: &str) {
    let card = testing::in_hand(s, print)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    loop {
        match s.pause().clone() {
            Pause::Commands(0) => return,
            Pause::Choice(choice) => {
                let picks: Vec<Pick> = choice.options.iter().take(choice.min as usize).cloned().collect();
                s.answer(&picks).unwrap();
            }
            Pause::Chance(_) => s.roll().unwrap(),
            other => panic!("{other:?}"),
        }
    }
}

pub(super) fn run(record: &crate::game::Record, goal: &Goal, speed_ups: SpeedUps) -> (f64, SearchStats) {
    let node = record.main_line_end();
    let (answer, stats) = odds_with(cards(), record, node, goal, Horizon::ThisTurn, speed_ups).unwrap();
    (number(answer), stats)
}

/// Every goal: the plain search, all speed-ups and each left out give the same odds. How many goals had odds strictly between 0 and 1, and the
/// positions searched without and with inert cards, summed: with every other speed-up but
/// thinning before the shuffle, which leaves out many of the same lines (M6 33), and
/// sure-out groups, which value Lillie's draw in place of its hands (M6 34).
fn same_odds(record: &crate::game::Record, goals: &[Goal]) -> (usize, u64, u64) {
    let none = SpeedUps::NONE;
    let all = SpeedUps::ALL;
    let with = SpeedUps {
        thin_before_shuffle: false,
        sure_out_groups: false,
        ..all
    };
    let without = SpeedUps {
        inert_cards: false,
        ..with
    };
    let (mut between, mut before, mut after) = (0, 0, 0);
    for goal in goals {
        let (plain, _) = run(record, goal, none);
        between += (plain > 0.0 && plain < 1.0) as usize;
        let each = SpeedUps::each_left_out().into_iter().map(|(_, s)| s);
        for speed_ups in std::iter::once(all).chain(each) {
            let (fast, _) = run(record, goal, speed_ups);
            assert!(
                close(fast, plain),
                "{goal:?} with {speed_ups:?}: {fast} vs {plain}"
            );
        }
        before += run(record, goal, without).1.positions;
        after += run(record, goal, with).1.positions;
    }
    (between, before, after)
}

/// Going second, after a Poké Pad that found nothing: Lillie's Determination in hand, and a
/// deck of Energy, blank Items, Pokémon the goal may not name and searches.
fn lillies_turn() -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 2),
        (MAKUHITA, 2),
        (MEDICHAM, 2),
        (FIGHTING, 12),
        (LILLIES_DETERMINATION, 2),
        (BLANK_SUPPORTER, 1),
        (BLANK_ITEM, 2),
        (POKE_PAD, 2),
        (ULTRA_BALL, 2),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        BLANK_ITEM,
        MAKUHITA,
        MEDICHAM,
    ];
    let prizes = [
        MAKUHITA,
        FIGHTING,
        BLANK_SUPPORTER,
        BLANK_ITEM,
        LILLIES_DETERMINATION,
        FIGHTING,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn after_lillies_determination_inert_cards_give_the_plain_searchs_odds_with_a_smaller_search() {
    let s = lillies_turn();
    let goals = [
        in_hand(RIOLU, 1),
        in_hand(ULTRA_BALL, 1),
        Goal::And {
            parts: vec![in_hand(RIOLU, 1), in_hand(ULTRA_BALL, 1)],
        },
        Goal::Or {
            parts: vec![in_hand(MEDICHAM, 2), in_hand(RIOLU, 1)],
        },
    ];
    let (between, before, after) = same_odds(s.record(), &goals);
    assert!(between >= 3, "{between} goals strictly between 0 and 1");
    // Under two thirds (under half before M6 23's hints shrank the search without them too).
    assert!(
        after * 3 < before * 2,
        "{after} positions with inert cards vs {before} without"
    );
}

#[test]
fn a_pokemon_whose_play_fires_a_trigger_is_never_inert() {
    // Drawing Meowth ex with Lillie's Determination: benched, it finds Boss's Orders. Drawing
    // a Fighting Energy instead doesn't, so the two draws stay apart.
    let deck = contents(&[
        (RIOLU, 2),
        (MEOWTH_EX, 1),
        (FIGHTING, 14),
        (LILLIES_DETERMINATION, 2),
        (BOSSS_ORDERS, 1),
        (BLANK_ITEM, 3),
        (POKE_PAD, 3),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        BLANK_ITEM,
        BLANK_ITEM,
        FIGHTING,
    ];
    let prizes = [
        RIOLU,
        FIGHTING,
        FIGHTING,
        POKE_PAD,
        BLANK_ITEM,
        LILLIES_DETERMINATION,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let (between, _, _) = same_odds(s.record(), &[in_hand(BOSSS_ORDERS, 1)]);
    assert_eq!(between, 1);
}

#[test]
fn a_card_a_search_can_take_back_from_the_discard_pile_is_never_inert() {
    // Ultra Ball discards Meowth ex or a Fighting Energy; Night Stretcher can take Meowth ex
    // back (as it could the Energy), and benched it finds Boss's Orders. Switch has a card
    // file, so it isn't inert either.
    let deck = contents(&[
        (RIOLU, 2),
        (MEOWTH_EX, 1),
        (FIGHTING, 14),
        (LILLIES_DETERMINATION, 2),
        (BOSSS_ORDERS, 1),
        (BLANK_ITEM, 2),
        (NIGHT_STRETCHER, 2),
        (ULTRA_BALL, 2),
        (SWITCH, 1),
        (POKE_PAD, 1),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        BLANK_ITEM,
        SWITCH,
        FIGHTING,
    ];
    let prizes = [
        RIOLU,
        FIGHTING,
        FIGHTING,
        ULTRA_BALL,
        BLANK_ITEM,
        LILLIES_DETERMINATION,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let (between, _, _) = same_odds(
        s.record(),
        &[
            in_hand(BOSSS_ORDERS, 1),
            Goal::And {
                parts: vec![in_hand(BOSSS_ORDERS, 1), in_hand(RIOLU, 1)],
            },
        ],
    );
    assert!(between >= 1, "{between}");
}

#[test]
fn a_pokemon_an_ability_needs_in_play_is_never_left_in_the_hand() {
    // Benching Solrock lets Lunatone's Lunar Cycle draw 3, so it isn't a play that only moves
    // a card out of the hand.
    let deck = contents(&[
        (RIOLU, 3),
        (LUNATONE, 2),
        (SOLROCK, 2),
        (FIGHTING, 20),
        (PSYCHIC, 32),
        (POKE_PAD, 1),
    ]);
    let hand = [LUNATONE, POKE_PAD, SOLROCK, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let goal = in_hand(RIOLU, 1);
    let (between, _, _) = same_odds(s.record(), std::slice::from_ref(&goal));
    assert_eq!(between, 1);
    // Lunar Cycle draws 3 of the 46 cards left, 3 of them Riolu (the one Poké Pad is played):
    // 1 - C(43,3) / C(46,3) = 1 - 12,341 / 15,180.
    let (odds, _) = run(s.record(), &goal, SpeedUps::ALL);
    assert!(close(odds, 2_839.0 / 15_180.0), "{odds}");
}

#[test]
fn an_energy_a_discard_cost_can_tell_apart_is_never_in_one_class_with_other_energy() {
    // After Lillie's Determination, drawing a Basic Fighting Energy lets Lunar Cycle draw 3;
    // a Psychic Energy doesn't.
    let deck = contents(&[
        (RIOLU, 3),
        (LUNATONE, 1),
        (SOLROCK, 1),
        (FIGHTING, 10),
        (PSYCHIC, 39),
        (POKE_PAD, 2),
        (LILLIES_DETERMINATION, 4),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        LILLIES_DETERMINATION,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let (between, _, _) = same_odds(s.record(), &[in_hand(RIOLU, 1)]);
    assert_eq!(between, 1);
}

#[test]
fn a_kind_of_effect_no_reader_knows_is_read_conservatively() {
    // The test kit's Unclassified Item (M6 35, ticket cards 01): its kind has an arm only in
    // the facts, which give the conservative answer to each. With it in the decklist no card
    // is inert, its effect isn't harmless, and no line rule classifies it.
    let list = contents(&[(RIOLU, 4), (testing::UNCLASSIFIED_ITEM, 4), (FIGHTING, 52)]);
    let goal = in_hand(RIOLU, 1);
    assert!(
        crate::solver::inert::Inert::new(
            cards(),
            &crate::solver::pieces::Needs::of(&goal),
            Some(&list),
            true
        )
        .is_none()
    );
    let facts = crate::engine::Effect::Unclassified.facts();
    assert!(!facts.known && !facts.harmless && !facts.classified);
    assert!(facts.shuffles_hand && facts.fills_deck && facts.takes_from_play && facts.reads_sizes);
    assert!(facts.draws && facts.moves_cards && facts.returns_from_play && facts.changes_pokemon_in_play);
    assert_eq!(facts.attaches, u32::MAX);
}

#[test]
fn a_pokemon_an_attach_or_devolve_reads_in_play_is_read_in_play() {
    // Energy Attach Item reads Benched Fighting Pokémon, Devolve Item evolved Fighting ones:
    // putting one into play can let them be used, so it's never a play that only moves a card
    // out of the hand. Abra (Psychic) isn't read.
    const ABRA: &str = "MEG-54";
    for item in [testing::ENERGY_ATTACH_ITEM, testing::DEVOLVE_ITEM] {
        let list = contents(&[(ABRA, 4), (MAKUHITA, 4), (item, 4), (FIGHTING, 48)]);
        let names = crate::solver::reach::names_read_in_play(cards(), &list);
        assert_eq!(names, vec!["Makuhita".to_string()], "{item}");
    }
}
