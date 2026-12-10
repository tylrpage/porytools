//! Energy attached goals on the one loop (ticket M6b 23, `docs/solver.md`, "One model: goal
//! parts declare pieces"): the part declares the Energy piece on X (put into play first when
//! none is), and the board rules (attach, accelerate) and the getting rules (searches, draws)
//! already there do the rest. Each board is small, with the prizes known (after a Poké Pad
//! that found nothing), and the rules' odds are checked against the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76) and Makuhita (MEG-72) are Basics; Mega Lucario
//! ex (MEG-77) evolves from Riolu; Hariyama (a Stage 1 with no Makuhita in play) can't be
//! played. Fighting Gong: "Search your deck for a Basic Fighting Energy card or a Basic
//! Fighting Pokémon, reveal it, and put it into your hand. Then, shuffle your deck." The
//! test-only Energy Attach Item: "Attach a Basic Fighting Energy card from your discard pile to
//! 1 of your Benched Fighting Pokémon." The test-only Draw 4 Supporter: "Shuffle your hand into
//! your deck. Then, draw 4 cards." A Psychic Energy counts for no Fighting.

use super::can_attack::{best_line, checked, lucario, no_way_of};
use super::draws_on_pieces::{board, c, deck_size};
use super::inert::PSYCHIC;
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, ENERGY_ATTACH_ITEM, in_hand, with_in_discard};
use crate::solver::{NoWay, Piece};

const FIGHTING_GONG: &str = "ASC-187";

/// At least `at_least` Energy of `energy` (Any with none) on the Pokémon.
fn energy_on(pokemon: &str, energy: Option<&str>, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: name(pokemon),
        energy: energy.map(Into::into),
        at_least,
    }
}

/// Mega Lucario ex on the Bench has one Fighting Energy (`board`): 2 is one attachment short.
/// The deck holds Psychic Energy (and what each board adds) so that Poké Pad can be played.
fn two_fighting() -> Goal {
    energy_on(MEGA_LUCARIO_EX, Some("Fighting"), 2)
}

#[test]
fn one_attachment_short_attaches_the_energy_from_the_hand() {
    let s = board(RIOLU, &[], &[FIGHTING, HARIYAMA, HARIYAMA], &[(PSYCHIC, 5)]);
    let (odds, answer) = checked(&s, &two_fighting());
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["attach Basic Fighting Energy"]);
    // Any Energy: the Psychic Energy counts.
    let s = board(RIOLU, &[], &[PSYCHIC, HARIYAMA, HARIYAMA], &[(PSYCHIC, 5)]);
    let (odds, answer) = checked(&s, &energy_on(MEGA_LUCARIO_EX, None, 2));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["attach Basic Psychic Energy"]);
}

#[test]
fn an_energy_that_doesnt_count_leaves_no_way() {
    // Fighting: the Psychic Energy in the hand doesn't count, and no Fighting Energy is left.
    let s = board(RIOLU, &[], &[PSYCHIC, HARIYAMA, HARIYAMA], &[(PSYCHIC, 5)]);
    let (odds, answer) = checked(&s, &two_fighting());
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Mega Lucario ex".into(),
            part: 0,
            piece: Piece::Energy { units: 1 },
        })
    );
    // Two short with one attachment and nothing accelerating: no way either.
    let s = board(RIOLU, &[], &[FIGHTING, FIGHTING, HARIYAMA], &[(PSYCHIC, 5)]);
    let (odds, answer) = checked(&s, &energy_on(MEGA_LUCARIO_EX, Some("Fighting"), 3));
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Mega Lucario ex".into(),
            part: 0,
            piece: Piece::Energy { units: 2 },
        })
    );
}

#[test]
fn acceleration_in_the_decklist_gives_the_second_energy() {
    // Mega Lucario ex on the Bench with one Fighting Energy, two short of 3: the Energy Attach
    // Item puts the Fighting Energy from the discard pile onto it, the attachment the other.
    let s = lucario(1, &[ENERGY_ATTACH_ITEM, FIGHTING], &[]);
    let spare = in_hand(&s, FIGHTING)[0];
    let s = with_in_discard(&s, &[spare]);
    let goal = energy_on(MEGA_LUCARIO_EX, Some("Fighting"), 3);
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert!(line.contains(&"Energy Attach Item".to_string()), "{line:?}");
    assert!(
        line.contains(&"attach Basic Fighting Energy".to_string()),
        "{line:?}"
    );
}

#[test]
fn an_energy_behind_a_search_is_found_then_attached() {
    // Fighting Gong finds the Fighting Energy in the deck; the attachment puts it on.
    for fighting in [1, 3] {
        let s = board(
            RIOLU,
            &[],
            &[FIGHTING_GONG, HARIYAMA, HARIYAMA],
            &[(FIGHTING, fighting)],
        );
        let (odds, answer) = checked(&s, &two_fighting());
        assert_eq!(odds, 1.0, "{fighting} Fighting");
        let line = best_line(&s, &answer);
        assert_eq!(line[0], "Fighting Gong", "{line:?}");
        assert_eq!(line.last().unwrap(), "attach Basic Fighting Energy", "{line:?}");
    }
}

#[test]
fn the_supporter_draws_for_the_energy() {
    // No Fighting Energy in the hand: the Draw 4 Supporter shuffles the Psychic Energy and the
    // two Hariyama back and draws 4, looking for a Fighting Energy.
    for fighting in [1, 2] {
        let s = board(
            RIOLU,
            &[],
            &[DRAW_4_SUPPORTER, PSYCHIC, HARIYAMA],
            &[(FIGHTING, fighting), (PSYCHIC, 7 - fighting)],
        );
        let n = deck_size(&s) + 3;
        let expected = 1.0 - c(n - fighting, 4) / c(n, 4);
        let (odds, _) = checked(&s, &two_fighting());
        assert!(close(odds, expected), "{fighting} Fighting: {odds} vs {expected}");
    }
}

#[test]
fn any_energy_is_attached_before_the_supporter() {
    // Any Energy: the Psychic Energy in the hand goes on before the shuffle, so the Draw 4
    // Supporter isn't needed.
    let s = board(
        RIOLU,
        &[],
        &[DRAW_4_SUPPORTER, PSYCHIC, HARIYAMA],
        &[(FIGHTING, 1), (PSYCHIC, 6)],
    );
    let (odds, answer) = checked(&s, &energy_on(MEGA_LUCARIO_EX, None, 2));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["attach Basic Psychic Energy"]);
}

#[test]
fn x_not_in_play_is_benched_first() {
    // Makuhita from the hand to the Bench, then the Fighting Energy onto it.
    let s = board(RIOLU, &[], &[MAKUHITA, FIGHTING, HARIYAMA], &[(PSYCHIC, 5)]);
    let (odds, answer) = checked(&s, &energy_on(MAKUHITA, Some("Fighting"), 1));
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        ["bench Makuhita", "attach Basic Fighting Energy"]
    );
}
