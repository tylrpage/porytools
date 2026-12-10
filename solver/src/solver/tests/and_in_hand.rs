//! An `and` adds its parts' pieces up (ticket M6b 19, `docs/solver.md`, "One model", "`and`"):
//! missing In hand cards are searched for like any card a way needs, a card can't serve twice
//! (the Rare Candy played to evolve isn't the one in hand at the end), and a shuffle-and-draw
//! Supporter is offered with In hand cards in the hand, valued (they go back and must be found
//! again). Each board's odds are checked against the reference search's.
//!
//! The cards, from their text: Mega Lucario ex (MEG-77) evolves from Riolu, Mega Brave {F}{F};
//! Riolu (MEG-76) Retreat Cost 2; Switch switches your Active with 1 of your Benched Pokémon;
//! Dreepy (ASC-158) a Basic; Dragapult ex (ASC-160) a Stage 2, Jet Headbutt {C}; Rare Candy:
//! choose 1 of your Basic Pokémon in play (not put into play this turn, not on your first turn)
//! and put a Stage 2 from your hand that evolves from it onto it; the test-only Item Search
//! Item: "Search your deck for an Item card, reveal it, and put it into your hand. Then,
//! shuffle your deck."; the test-only Draw 4 Supporter: "Shuffle your hand into your deck.
//! Then, draw 4 cards."

use super::can_attack::{best_line, can_attack, checked, lucario, no_way_of, outs_of};
use super::draws_on_pieces::{c, deck_size, switch_needed};
use super::in_play_piece::{
    DRAGAPULT_EX, DREEPY, RARE_CANDY, board, in_hand_of, in_play, jet_headbutt, line_end,
};
use super::inert::{PSYCHIC, SWITCH};
use super::*;
use crate::cards::testing::{EVOLVE_DRAW_STAGE_2, ITEM_SEARCH_ITEM, in_hand as hand_ids};
use crate::solver::{NoWay, OutKind, OutPlace, Piece, Place};

fn mega_brave_and_rare_candy() -> Goal {
    Goal::And {
        parts: vec![
            can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
            in_hand_of(RARE_CANDY, 1),
        ],
    }
}

fn jet_headbutt_and_rare_candy() -> Goal {
    Goal::And {
        parts: vec![jet_headbutt(), in_hand_of(RARE_CANDY, 1)],
    }
}

#[test]
fn the_rare_candy_behind_a_search_is_found_beside_the_switch() {
    // Switch and the attachment make Mega Brave; Item Search Item finds the Rare Candy.
    let s = lucario(1, &[SWITCH, ITEM_SEARCH_ITEM], &[(RARE_CANDY, 1)]);
    let (odds, answer) = checked(&s, &mega_brave_and_rare_candy());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert!(line.contains(&"Item Search Item".to_string()), "{line:?}");
    let end = line_end(&s, &answer);
    assert_eq!(hand_ids(&end, RARE_CANDY).len(), 1);
    // The missing In hand card is an out like the pieces' cards.
    let outs = outs_of(&answer);
    for out in [
        (RARE_CANDY.into(), OutPlace::Deck, OutKind::Named),
        (ITEM_SEARCH_ITEM.into(), OutPlace::Hand, OutKind::Search),
        (SWITCH.into(), OutPlace::Hand, OutKind::Named),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

#[test]
fn one_search_for_two_missing_cards_finds_only_one() {
    // Switch and Rare Candy both in the deck, one Item Search Item: no line with no draw.
    let s = lucario(1, &[ITEM_SEARCH_ITEM], &[(SWITCH, 1), (RARE_CANDY, 1)]);
    let (odds, answer) = checked(&s, &mega_brave_and_rare_candy());
    assert_eq!(odds, 0.0);
    // Not a piece with no way: a draw may still find either.
    assert_eq!(no_way_of(&answer), None);
    let outs = outs_of(&answer);
    for out in [
        (RARE_CANDY.into(), OutPlace::Deck, OutKind::Named),
        (SWITCH.into(), OutPlace::Deck, OutKind::Named),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

#[test]
fn rare_candy_needed_twice_one_to_evolve_and_one_to_hold() {
    // Dreepy Active with an Energy: Rare Candy evolves it into Dragapult ex for Jet Headbutt
    // {C}. Alone, the Rare Candy in hand does it.
    let s = board(
        DREEPY,
        &[RARE_CANDY, DRAGAPULT_EX, ITEM_SEARCH_ITEM, HARIYAMA],
        &[],
    );
    let (odds, _) = checked(&s, &jet_headbutt());
    assert_eq!(odds, 1.0);
    // With Rare Candy in hand too, that one can't serve twice, and there's no other.
    let (odds, answer) = checked(&s, &jet_headbutt_and_rare_candy());
    assert_eq!(odds, 0.0);
    // The kept Rare Candy serves no way, and Dreepy has nothing else to evolve it (M6b 25):
    // the In play piece has no way.
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Dragapult ex".into(),
            part: 0,
            piece: Piece::InPlay {
                count: 1,
                more: false
            },
        })
    );
    // The deck holds no other Rare Candy: nothing in the deck is an out.
    assert!(
        outs_of(&answer).iter().all(|o| o.1 != OutPlace::Deck),
        "{:?}",
        outs_of(&answer)
    );
    // A second in the deck, behind the search: one evolves, the other is held.
    let s = board(
        DREEPY,
        &[RARE_CANDY, DRAGAPULT_EX, ITEM_SEARCH_ITEM, HARIYAMA],
        &[(RARE_CANDY, 1)],
    );
    let (odds, answer) = checked(&s, &jet_headbutt_and_rare_candy());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert!(line.contains(&"Rare Candy".to_string()), "{line:?}");
    let end = line_end(&s, &answer);
    assert_eq!(hand_ids(&end, RARE_CANDY).len(), 1);
    let outs = outs_of(&answer);
    for out in [
        (RARE_CANDY.into(), OutPlace::Deck, OutKind::Named),
        (ITEM_SEARCH_ITEM.into(), OutPlace::Hand, OutKind::Search),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

#[test]
fn the_supporter_shuffles_the_rare_candy_back_and_draws_for_it_and_switch() {
    // Riolu Active with nothing attached (no retreat): Switch, in the deck, is the only way to
    // the Active Spot. The Energy goes onto Mega Lucario ex, then the Draw 4 Supporter
    // shuffles the Rare Candy back with the hand and draws 4: Mega Brave and Rare Candy in
    // hand need a Switch and a Rare Candy among them. Without it there's no line.
    for (switches, candies) in [(1, 0), (2, 0), (1, 1)] {
        let s = switch_needed(
            &[FIGHTING, RARE_CANDY],
            &[
                (SWITCH, switches),
                (RARE_CANDY, candies),
                (PSYCHIC, 7 - switches - candies),
            ],
        );
        // The deck, and the Rare Candy and Hariyama shuffled back.
        let n = deck_size(&s) + 2;
        let b = 1 + candies;
        let all = c(n, 4);
        let expected = 1.0 - c(n - switches, 4) / all - c(n - b, 4) / all + c(n - switches - b, 4) / all;
        let (odds, answer) = checked(&s, &mega_brave_and_rare_candy());
        assert!(
            close(odds, expected),
            "{switches} Switch, {candies} more Rare Candy: {odds} vs {expected}"
        );
        let line = best_line(&s, &answer);
        assert_eq!(
            line[..2],
            ["attach Basic Fighting Energy", "Draw 4 Supporter"],
            "{line:?}"
        );
    }
}

#[test]
fn with_no_rare_candy_in_hand_the_supporter_draws_for_both() {
    // As above with Hariyama in place of the Rare Candy: every Rare Candy is in the deck.
    for (switches, candies) in [(1, 1), (2, 1), (1, 2)] {
        let s = switch_needed(
            &[FIGHTING, HARIYAMA],
            &[
                (SWITCH, switches),
                (RARE_CANDY, candies),
                (PSYCHIC, 7 - switches - candies),
            ],
        );
        // The deck, and the two Hariyama shuffled back.
        let n = deck_size(&s) + 2;
        let all = c(n, 4);
        let expected =
            1.0 - c(n - switches, 4) / all - c(n - candies, 4) / all + c(n - switches - candies, 4) / all;
        let (odds, answer) = checked(&s, &mega_brave_and_rare_candy());
        assert!(
            close(odds, expected),
            "{switches} Switch, {candies} Rare Candy: {odds} vs {expected}"
        );
        let line = best_line(&s, &answer);
        assert_eq!(
            line[..2],
            ["attach Basic Fighting Energy", "Draw 4 Supporter"],
            "{line:?}"
        );
    }
}

#[test]
fn rare_candy_into_an_evolve_draw_may_find_the_second_rare_candy() {
    // The goal is the test-only Evolve Draw Stage 2 in play and a Rare Candy in hand (the
    // Ability: "Draw 3 cards" when played from the hand to evolve). One Rare Candy in hand,
    // one in the deck: playing the held one is the only line (the Stage 2 isn't in play
    // otherwise), and its draw of 3 finds the other with chance 3 in the deck's size.
    let s = board(MAKUHITA, &[RARE_CANDY, EVOLVE_DRAW_STAGE_2], &[(RARE_CANDY, 1)]);
    let goal = Goal::And {
        parts: vec![
            in_play(EVOLVE_DRAW_STAGE_2, Place::InPlay),
            in_hand_of(RARE_CANDY, 1),
        ],
    };
    let (odds, answer) = checked(&s, &goal);
    let expected = 3.0 / deck_size(&s) as f64;
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert_eq!(best_line(&s, &answer)[0], "Rare Candy");
}
