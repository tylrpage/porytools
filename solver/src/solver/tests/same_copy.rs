//! Same copy (ticket M6b 30, `docs/solver.md`, "Goals", "Same copy"): within one `and`, after
//! its `or`s are spread out, the Can attack and Energy attached parts naming the same Pokémon
//! are about one copy of it, which must meet all of them. Each part is still counted on its
//! own on that copy; In play parts stay plain counts. Boards worked out by hand from the card
//! text: Riolu MEG-76 (Accelerating Stab {F}), Makuhita MEG-72 (Corkscrew Punch {F}), Basic
//! Energy providing their one type.

use super::*;
use crate::engine::{Command, Session};
use crate::solver::Place;

const FIRE: &str = "MEE-10";
const PSYCHIC: &str = "MEE-5";

fn can_attack(pokemon: &str, attack: &str) -> Goal {
    Goal::CanAttack {
        pokemon: name(pokemon),
        attack: attack.into(),
    }
}

fn energy_on(pokemon: &str, energy: Option<&str>, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: name(pokemon),
        energy: energy.map(String::from),
        at_least,
    }
}

fn in_play(prints: &[&str]) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: prints.iter().map(|p| name(p)).collect(),
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::InPlay,
    }
}

fn and(parts: Vec<Goal>) -> Goal {
    Goal::And { parts }
}

fn or(parts: Vec<Goal>) -> Goal {
    Goal::Or { parts }
}

/// Going second: `hand[0]` Active and the next `bench` cards Benched on your turn 1; each of
/// `attach` is one turn's attachment of an Energy from the hand, onto the Pokémon at `to` (0 the
/// Active, `i` the `i`th Benched). Makuhita fills the hand, the deck and every draw. With
/// `fresh`, one more turn starts, its attachment unused.
fn board(hand: &[&str], bench: usize, attach: &[(&str, usize)], fresh: bool) -> Session<'static> {
    let mut hand: Vec<&str> = hand.to_vec();
    hand.resize(7, MAKUHITA);
    let mut deck: Contents = Vec::new();
    for print in &hand {
        match deck.iter_mut().find(|(p, _)| p == print) {
            Some((_, n)) => *n += 1,
            None => deck.push(((*print).into(), 1)),
        }
    }
    let used: u32 = deck.iter().map(|(_, n)| n).sum();
    match deck.iter_mut().find(|(p, _)| p == MAKUHITA) {
        Some((_, n)) => *n += 60 - used,
        None => deck.push((MAKUHITA.into(), 60 - used)),
    }
    let mut s = your_turn_1_going_second(deck, &hand, bench, &[MAKUHITA; 6], MAKUHITA);
    for (turn, (energy, to)) in attach.iter().enumerate() {
        if turn > 0 {
            next_turn(&mut s, MAKUHITA);
        }
        let me = &s.state().players[0];
        let onto = if *to == 0 {
            me.active.as_ref().unwrap().stack[0]
        } else {
            me.bench[to - 1].stack[0]
        };
        let card = crate::cards::testing::in_hand(&s, energy)[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
    }
    if fresh {
        next_turn(&mut s, MAKUHITA);
    }
    s
}

fn holds(s: &Session, goal: &Goal) -> bool {
    let record = s.record();
    odds(cards(), record, record.main_line_end(), goal, Horizon::ThisTurn).unwrap() == GoalOdds::AlreadyTrue
}

/// The reference search's odds (nothing sped up).
fn reference(s: &Session, goal: &Goal) -> f64 {
    let record = s.record();
    solved(record, record.main_line_end(), goal, SpeedUps::NONE)
}

fn fire_and_psychic_on_riolu() -> Goal {
    and(vec![
        energy_on(RIOLU, Some("Fire"), 1),
        energy_on(RIOLU, Some("Psychic"), 1),
    ])
}

#[test]
fn two_copies_each_meeting_one_part_dont_hold_the_and() {
    // Active Riolu with Fire, Benched Riolu with Psychic, this turn's attachment used.
    let s = board(
        &[RIOLU, RIOLU, FIRE, PSYCHIC],
        1,
        &[(FIRE, 0), (PSYCHIC, 1)],
        false,
    );
    let goal = fire_and_psychic_on_riolu();
    assert!(!holds(&s, &goal));
    assert_eq!(reference(&s, &goal), 0.0);
    // Each part alone still holds.
    assert!(holds(&s, &energy_on(RIOLU, Some("Fire"), 1)));
    assert!(holds(&s, &energy_on(RIOLU, Some("Psychic"), 1)));
}

#[test]
fn one_copy_meeting_both_parts_holds_the_and() {
    // Active Riolu with Fire and Psychic, Benched Riolu with nothing.
    let s = board(
        &[RIOLU, RIOLU, FIRE, PSYCHIC],
        1,
        &[(FIRE, 0), (PSYCHIC, 0)],
        false,
    );
    assert!(holds(&s, &fire_and_psychic_on_riolu()));
    // Psychic on the Benched one instead: no.
    let s = board(
        &[RIOLU, RIOLU, FIRE, PSYCHIC],
        1,
        &[(FIRE, 0), (PSYCHIC, 1)],
        false,
    );
    assert!(!holds(&s, &fire_and_psychic_on_riolu()));
}

#[test]
fn the_reference_search_attaches_to_the_copy_that_meets_both() {
    // Active Riolu with Fire, Benched Riolu with Psychic, a second Psychic in hand and this
    // turn's attachment unused: attaching it to the Active Riolu holds the goal, every time.
    let s = board(
        &[RIOLU, RIOLU, FIRE, PSYCHIC, PSYCHIC],
        1,
        &[(FIRE, 0), (PSYCHIC, 1)],
        true,
    );
    let goal = fire_and_psychic_on_riolu();
    assert!(!holds(&s, &goal));
    assert_eq!(reference(&s, &goal), 1.0);
    assert_eq!(odds_at(s.record(), s.record().main_line_end(), &goal), 1.0);
}

#[test]
fn can_attack_with_x_and_n_energy_on_x_needs_the_active_x_to_hold_the_n() {
    let goal = and(vec![
        can_attack(RIOLU, "Accelerating Stab"),
        energy_on(RIOLU, None, 2),
    ]);
    // Active Riolu with Fighting (pays Stab), Benched Riolu with Fire and Fire.
    let split = board(
        &[RIOLU, RIOLU, FIGHTING, FIRE, FIRE],
        1,
        &[(FIGHTING, 0), (FIRE, 1), (FIRE, 1)],
        false,
    );
    assert!(!holds(&split, &goal));
    assert_eq!(reference(&split, &goal), 0.0);
    // Active Riolu with Fighting and Fire: the Fighting that pays Stab counts toward the 2.
    let one = board(
        &[RIOLU, RIOLU, FIGHTING, FIRE],
        1,
        &[(FIGHTING, 0), (FIRE, 0)],
        false,
    );
    assert!(holds(&one, &goal));
}

#[test]
fn one_unit_that_counts_as_every_type_passes_a_fire_and_a_psychic_part() {
    let s = board(&[RIOLU, EVERY_TYPE_ENERGY], 0, &[(EVERY_TYPE_ENERGY, 0)], false);
    assert!(holds(&s, &fire_and_psychic_on_riolu()));
    // The same unit pays Stab's {F} and counts for both parts too.
    let goal = and(vec![
        can_attack(RIOLU, "Accelerating Stab"),
        energy_on(RIOLU, Some("Fire"), 1),
        energy_on(RIOLU, Some("Psychic"), 1),
    ]);
    assert!(holds(&s, &goal));
    // Still one unit: not 2 Fire.
    assert!(!holds(&s, &energy_on(RIOLU, Some("Fire"), 2)));
}

#[test]
fn an_or_inside_the_and_binds_per_alternative() {
    let goal = and(vec![
        or(vec![
            can_attack(RIOLU, "Accelerating Stab"),
            can_attack(MAKUHITA, "Corkscrew Punch"),
        ]),
        energy_on(RIOLU, Some("Fire"), 1),
    ]);
    // Active Makuhita with Fighting, Benched Riolu with Fire: holds through Makuhita, the
    // Energy on any Riolu.
    let s = board(
        &[MAKUHITA, RIOLU, FIGHTING, FIRE],
        1,
        &[(FIGHTING, 0), (FIRE, 1)],
        false,
    );
    assert!(holds(&s, &goal));
    // Active Riolu with Fighting, Benched Riolu with Fire, no Makuhita in play: the Riolu
    // alternative needs both on one Riolu.
    let s = board(
        &[RIOLU, RIOLU, FIGHTING, FIRE],
        1,
        &[(FIGHTING, 0), (FIRE, 1)],
        false,
    );
    assert!(!holds(&s, &goal));
    assert_eq!(reference(&s, &goal), 0.0);
}

#[test]
fn in_play_parts_stay_plain_counts() {
    // One Riolu Active, nothing Benched.
    let s = board(&[RIOLU, FIGHTING], 0, &[(FIGHTING, 0)], false);
    assert!(holds(
        &s,
        &and(vec![in_play(&[RIOLU]), in_play(&[RIOLU, MAKUHITA])])
    ));
    // The Riolu an In play part counts is the copy of a Can attack part too.
    assert!(holds(
        &s,
        &and(vec![
            in_play(&[RIOLU]),
            can_attack(RIOLU, "Accelerating Stab"),
            energy_on(RIOLU, Some("Fighting"), 1),
        ])
    ));
}
