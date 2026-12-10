//! Same-name parts fold into one wanted Pokémon (ticket M6b 32, `docs/solver.md`, "The list",
//! "Same copy"): Can attack and Energy attached parts of one `and` naming the same Pokémon ask
//! one copy of it for all their Energy, each part counted on its own on that copy. Each board
//! is small, with the prizes known (after a Poké Pad that found nothing), and the rules' odds are
//! checked against the reference search's (`checked`).
//!
//! The cards, from their text: Mega Lucario ex (MEG-77) evolves from Riolu, Aura Jab {F} and
//! Mega Brave {F}{F}; Makuhita (MEG-72) is a Basic, Corkscrew Punch {F} and Confront {F}{F};
//! Riolu (MEG-76) Retreat Cost 2. Switch switches your Active with 1 of your Benched Pokémon.
//! The test-only Energy Attach Item: "Attach a Basic Fighting Energy card from your discard pile
//! to 1 of your Benched Fighting Pokémon." The test-only Draw 4 Supporter: "Shuffle your hand
//! into your deck. Then, draw 4 cards." Basic Energy provides its one type.

use super::can_attack::{best_line, can_attack, checked, competing_of, lucario, no_way_of, outs_of};
use super::draws_on_pieces::{board, c, deck_size};
use super::inert::{PSYCHIC, SWITCH};
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, ENERGY_ATTACH_ITEM, in_hand, with_in_discard};
use crate::solver::{NoWay, OutKind, OutPlace, Piece};

fn energy_on(pokemon: &str, energy: Option<&str>, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: name(pokemon),
        energy: energy.map(Into::into),
        at_least,
    }
}

fn and(parts: Vec<Goal>) -> Goal {
    Goal::And { parts }
}

/// 2 Fighting and 1 Psychic on Mega Lucario ex: with its one Fighting, short a Fighting and a
/// Psychic, two cards.
fn two_fighting_and_psychic() -> Goal {
    and(vec![
        energy_on(MEGA_LUCARIO_EX, Some("Fighting"), 2),
        energy_on(MEGA_LUCARIO_EX, Some("Psychic"), 1),
    ])
}

#[test]
fn two_types_one_attachment_short_with_an_accelerator() {
    // Mega Lucario ex Benched with one Fighting; a Fighting in the discard pile, the Energy
    // Attach Item and a Psychic in the hand: the Item puts the Fighting on, the attachment the
    // Psychic.
    let s = lucario(1, &[ENERGY_ATTACH_ITEM, PSYCHIC], &[]);
    let spare = in_hand(&s, FIGHTING)[0];
    let s = with_in_discard(&s, &[spare]);
    let (odds, answer) = checked(&s, &two_fighting_and_psychic());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert!(line.contains(&"Energy Attach Item".to_string()), "{line:?}");
    assert!(
        line.contains(&"attach Basic Psychic Energy".to_string()),
        "{line:?}"
    );
}

#[test]
fn two_types_with_nothing_accelerating_is_0_naming_the_energy_piece() {
    // A Fighting and a Psychic in the hand, one attachment: each part alone holds, both don't.
    let s = board(RIOLU, &[], &[FIGHTING, PSYCHIC, HARIYAMA], &[(PSYCHIC, 5)]);
    let (odds, answer) = checked(&s, &two_fighting_and_psychic());
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Mega Lucario ex".into(),
            part: 0,
            piece: Piece::Energy { units: 2 },
        })
    );
    assert_eq!(competing_of(&answer), []);
    for part in [
        energy_on(MEGA_LUCARIO_EX, Some("Fighting"), 2),
        energy_on(MEGA_LUCARIO_EX, Some("Psychic"), 1),
    ] {
        assert_eq!(checked(&s, &part).0, 1.0);
    }
}

#[test]
fn can_attack_with_one_more_energy_than_the_cost() {
    let goal = and(vec![
        can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
        energy_on(MEGA_LUCARIO_EX, None, 3),
    ]);
    // Mega Lucario ex Benched with Mega Brave paid: Switch, then the Fighting from the hand is
    // the third Energy.
    let s = lucario(2, &[SWITCH], &[]);
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Switch", "attach Basic Fighting Energy"]);
    // No Switch: the retreat needs the attachment onto Riolu, and then the third Energy has
    // none. Mega Brave alone holds by the retreat.
    let s = lucario(2, &[], &[]);
    assert_eq!(checked(&s, &goal).0, 0.0);
    assert_eq!(checked(&s, &can_attack(MEGA_LUCARIO_EX, "Mega Brave")).0, 1.0);
}

#[test]
fn two_attacks_on_one_x_ask_the_dearer_cost_not_the_sum() {
    // Aura Jab {F} and Mega Brave {F}{F}, each paid on its own from the same Energy: with one
    // Fighting on Mega Lucario ex, Switch and the attachment pay both.
    let goal = and(vec![
        can_attack(MEGA_LUCARIO_EX, "Aura Jab"),
        can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
    ]);
    let s = lucario(1, &[SWITCH], &[]);
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Switch", "attach Basic Fighting Energy"]);
}

#[test]
fn two_attacks_on_an_x_coming_into_play_this_turn() {
    // Makuhita benched from the hand, the Energy Attach Item puts the Fighting from the discard
    // pile on it, Switch brings it Active and the attachment pays Confront {F}{F}.
    let goal = and(vec![
        can_attack(MAKUHITA, "Corkscrew Punch"),
        can_attack(MAKUHITA, "Confront"),
    ]);
    let s = lucario(1, &[MAKUHITA, ENERGY_ATTACH_ITEM, SWITCH, FIGHTING], &[]);
    let spare = in_hand(&s, FIGHTING)[0];
    let s = with_in_discard(&s, &[spare]);
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line[0], "bench Makuhita", "{line:?}");
    assert!(line.contains(&"Energy Attach Item".to_string()), "{line:?}");
    assert!(line.contains(&"Switch".to_string()), "{line:?}");
    // No accelerator: Confront is two short with one attachment.
    let s = lucario(1, &[MAKUHITA, SWITCH], &[]);
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Makuhita".into(),
            part: 0,
            piece: Piece::Energy { units: 2 },
        })
    );
}

#[test]
fn the_supporter_draws_for_the_one_card_that_meets_both() {
    // Psychic and at least 2 Energy on Mega Lucario ex (one Fighting on it): a Psychic Energy
    // meets both, a Fighting only the 2. The Draw 4 Supporter shuffles the hand back (3 cards)
    // and draws 4, looking for a Psychic.
    let goal = and(vec![
        energy_on(MEGA_LUCARIO_EX, Some("Psychic"), 1),
        energy_on(MEGA_LUCARIO_EX, None, 2),
    ]);
    for psychic in [1, 2] {
        let s = board(
            RIOLU,
            &[],
            &[DRAW_4_SUPPORTER, HARIYAMA, HARIYAMA],
            &[(PSYCHIC, psychic), (FIGHTING, 7 - psychic)],
        );
        let n = deck_size(&s) + 3;
        let expected = 1.0 - c(n - psychic, 4) / c(n, 4);
        let (odds, answer) = checked(&s, &goal);
        assert!(close(odds, expected), "{psychic} Psychic: {odds} vs {expected}");
        // The outs read the folded Energy: the Psychic Energy, not the Fighting.
        let outs = outs_of(&answer);
        assert!(
            outs.contains(&(PSYCHIC.to_string(), OutPlace::Deck, OutKind::Named)),
            "{outs:?}"
        );
        assert!(!outs.iter().any(|(p, _, _)| p == FIGHTING), "{outs:?}");
    }
}
