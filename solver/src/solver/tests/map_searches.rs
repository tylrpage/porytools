//! Searches and recoveries as ways (ticket M6c 06, `docs/solver.md`, "The map of ways"): the
//! goal "X is Active" on small boards where the way to it needs a card from the deck or the
//! discard pile. Each board is checked three ways (`map_active::checked`): never above the
//! reference search, never below the site's solver at any thinning level, and the dump naming
//! each way of the line.
//!
//! The cards, from their text: Ultra Ball: "You can use this card only if you discard 2 other
//! cards from your hand. Search your deck for a Pokémon, reveal it, and put it into your hand.
//! Then, shuffle your deck." Poké Pad: "Search your deck for a Pokémon that doesn't have a Rule
//! Box, reveal it, and put it into your hand. Then, shuffle your deck." Pecharunt ex (a Basic
//! Pokémon ex, a Rule Box) and its Subjugating Chains: "Once during your turn, you may switch 1
//! of your Benched Darkness Pokémon, except any Pecharunt ex, with your Active Pokémon. …"
//! Pawniard (PR-SV-111), Basic Darkness. Makuhita (MEG-72), Basic, Retreat Cost 2. Switch:
//! "Switch your Active Pokémon with 1 of your Benched Pokémon." Item Recovery Item (test-only):
//! "Put an Item card from your discard pile into your hand." The rulebook: 6 Prize cards are
//! set face down from the deck at the start, unseen until taken; searching the deck lets the
//! player see which cards are there, so the first search is also the first look at which are
//! prized (`docs/engine.md`, "Unknown prizes").

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked, played, ways};
use super::*;
use crate::cards::testing::prints;
use crate::cards::testing::{DRAW_4_SUPPORTER, ITEM_RECOVERY_ITEM, as_you_saw_it, with_in_discard};
use crate::engine::{Command, Outcome, Pause, Session};
use crate::solver::Place;

const PECHARUNT_EX: &str = "SFA-39";
const PAWNIARD: &str = "PR-SV-111";

fn active_is(s: &Session, print: &str) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(print)
}

fn pawniard_active() -> Goal {
    in_play(PAWNIARD, Place::Active)
}

/// Going second at your first turn: Makuhita Active with no Energy (it can't retreat), Pawniard
/// Benched, `search` and 4 Hariyama in the hand (and the turn's draw, a Hariyama). One
/// Pecharunt ex in the deck; the rest of the 60 Hariyama, 6 of them prized.
fn pecharunt_in_the_deck(search: &'static str) -> Session<'static> {
    pecharunt_in_the_deck_with(search, &[])
}

/// As `pecharunt_in_the_deck`, with `more` in the hand in place of Hariyama.
fn pecharunt_in_the_deck_with(search: &'static str, more: &[&'static str]) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 1), (PAWNIARD, 1), (PECHARUNT_EX, 1), (search, 1)];
    let mut hand = vec![MAKUHITA, PAWNIARD, search];
    for &card in more {
        list.push((card, 1));
        hand.push(card);
    }
    while hand.len() < 7 {
        hand.push(HARIYAMA);
    }
    your_turn_1_going_second(decklist(&list), &hand, 1, &[HARIYAMA; 6], HARIYAMA)
}

/// Poké Pad from the hand played, finding nothing (the prizes are the 6 Hariyama): the player
/// has looked at their deck.
fn deck_seen(mut s: Session<'static>) -> Session<'static> {
    let card = crate::cards::testing::in_hand(&s, POKE_PAD)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    if let Pause::Chance(_) = s.pause() {
        s.call(Outcome::Cards(prints(&[HARIYAMA; 6]))).unwrap();
    }
    s.answer(&[]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

#[test]
fn pecharunt_ex_searched_for_benched_and_its_subjugating_chains_used() {
    // Poké Pad played first, finding nothing: you've seen your deck, so Ultra Ball finds
    // Pecharunt ex with no chance.
    let s = deck_seen(pecharunt_in_the_deck_with(ULTRA_BALL, &[POKE_PAD]));
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(
        ways(&answer),
        ["Ultra Ball", "bench", "Pecharunt ex's Subjugating Chains"]
    );
    assert!(active_is(&played(&s, &answer), PAWNIARD));
    // The search is a way to Pecharunt ex in the hand, needing it in the deck: read from
    // Ultra Ball's card file (what its search moves and its filter), narrowed by the piece.
    assert!(
        answer
            .dump
            .contains("Pecharunt ex passing [Pokemon, Stage(Basic)] passing [Pokemon] in the deck: holds"),
        "{}",
        answer.dump
    );
    assert!(answer.dump.contains("deck → hand"), "{}", answer.dump);
}

#[test]
fn before_the_first_deck_search_the_one_pecharunt_ex_may_be_prized() {
    // As you saw it: none of your prizes known. Ultra Ball is your first look at your deck,
    // so it opens the Prizes chance: which 6 of your 52 unseen cards (60 less the 7 in your
    // opening hand and the turn's draw) are prized. It finds Pecharunt ex unless it is one of
    // them: 1 - C(51,5) / C(52,6) = 1 - 6/52.
    let s = as_you_saw_it(&pecharunt_in_the_deck(ULTRA_BALL), 0);
    let answer = checked(&s, &pawniard_active());
    let closed_form = 1.0 - 6.0 / 52.0;
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
    assert_eq!(
        ways(&answer),
        ["Ultra Ball", "bench", "Pecharunt ex's Subjugating Chains"]
    );
    // The line shown is its likeliest end: Pecharunt ex not prized.
    assert!(active_is(&played(&s, &answer), PAWNIARD));
    assert!(answer.dump.contains("ANSWER  88.46%"), "{}", answer.dump);
}

#[test]
fn a_search_whose_filter_passes_nothing_a_way_needs_is_not_played() {
    // Poké Pad finds only a Pokémon without a Rule Box: never Pecharunt ex.
    let s = pecharunt_in_the_deck(POKE_PAD);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.line, []);
    assert!(
        answer.dump.contains(
            "Pecharunt ex passing [Basic] passing [Pokemon, NoRuleBox] in the deck: doesn't hold, no way"
        ) || answer.dump.contains("NoRuleBox"),
        "{}",
        answer.dump
    );
    assert!(!answer.dump.contains("Poké Pad, "), "{}", answer.dump);
}

/// Going second at your first turn: Makuhita Active with no Energy, Riolu Benched, Item
/// Recovery Item and 4 Hariyama in the hand, and `discarded` (from the opening hand) in the
/// discard pile.
fn recovery_board(discarded: &'static str) -> Session<'static> {
    let list = [(MAKUHITA, 1), (RIOLU, 1), (SWITCH, 1), (ITEM_RECOVERY_ITEM, 1)];
    let hand = [
        MAKUHITA,
        RIOLU,
        ITEM_RECOVERY_ITEM,
        discarded,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(decklist(&list), &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let card = crate::cards::testing::in_hand(&s, discarded)[0];
    with_in_discard(&s, &[card])
}

#[test]
fn switch_taken_back_from_the_discard_pile_by_a_recovery() {
    let s = recovery_board(SWITCH);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Item Recovery Item", "Switch"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
    assert!(answer.dump.contains("discard pile → hand"), "{}", answer.dump);
}

#[test]
fn with_no_item_in_the_discard_pile_the_recovery_is_dead() {
    let s = recovery_board(HARIYAMA);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.line, []);
    assert!(
        answer.dump.contains("in the discard pile: doesn't hold"),
        "{}",
        answer.dump
    );
}

#[test]
fn a_card_still_in_the_deck_can_arrive_by_a_draw() {
    // Makuhita Active (it can't retreat), Riolu Benched, Draw 4 Supporter ("Shuffle your hand
    // into your deck. Then, draw 4 cards.") in the hand, Switch in the deck, the rest
    // Hariyama; no prize known. Switch is one of the 52 unseen cards: not prized with chance
    // 46/52, then one of the 51 cards of the deck once the hand's 5 other cards are shuffled
    // in, and drawn with chance 4/51.
    let list = [(MAKUHITA, 1), (RIOLU, 1), (SWITCH, 1), (DRAW_4_SUPPORTER, 1)];
    let hand = [
        MAKUHITA,
        RIOLU,
        DRAW_4_SUPPORTER,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(decklist(&list), &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let s = as_you_saw_it(&s, 0);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    let closed_form = 46.0 / 52.0 * 4.0 / 51.0;
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
    assert_eq!(ways(&answer), ["Draw 4 Supporter", "Switch"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}
