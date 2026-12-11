//! Attack damage (ticket M4 12): base damage, then Weakness (×2), then Resistance (−30), not
//! below 0. Through the engine's seam: a record node plus an attack gives its `damage`
//! change. The opponent has a real Active (a known deck), since the passive opponent's
//! placeholder has neither. The rest of the damage order (effects on the attacker and on the
//! Defending Pokémon, Weakness and Resistance modifiers, prevention; ticket M8 02) is tested
//! in the crate (`engine::damage`), where the test-only Tools and Stadiums are.

mod common;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Command, Opponent, Outcome, Pause, Pick, Session};
use porytools_solver::game::action::{ChangeKind, Coin, ConditionKind};
use porytools_solver::game::record::Contents;
use porytools_solver::game::{self, Id, Player};

/// Psychic, Weakness Darkness, Resistance Fighting, 130 HP.
const MEWTWO: &str = "SCR-59";
/// Darkness; Claw Slash {D}: 20.
const SNEASEL: &str = "PRE-61";
/// Fighting; Beat {F}: 10.
const MEDITITE: &str = "SCR-77";
/// Fighting; Poison Jab {F}: 10, "Your opponent's Active Pokémon is now Poisoned."
const GLIGAR: &str = "PFL-49";
const DARKNESS: &str = "MEE-7";
const FIGHTING: &str = "MEE-6";
const PSYCHIC: &str = "MEE-5";

fn strs(prints: &[&str]) -> Vec<String> {
    prints.iter().map(|p| p.to_string()).collect()
}

fn your_deck() -> Contents {
    vec![
        (SNEASEL.into(), 4),
        (MEDITITE.into(), 4),
        (GLIGAR.into(), 4),
        (DARKNESS.into(), 24),
        (FIGHTING.into(), 24),
    ]
}

fn active(s: &Session, player: Player) -> Id {
    s.state().players[player as usize].active.as_ref().unwrap().stack[0]
}

/// At your turn 1's commands going second, `attacker` your Active with `energy` in hand,
/// against `opponent` (a known deck when given, else the passive opponent).
fn your_turn_1<'c>(cards: &'c Cards, attacker: &str, energy: &str, opponent: Opponent) -> Session<'c> {
    let known = matches!(opponent, Opponent::Deck(_));
    let mut s = Session::new_game(cards, your_deck(), opponent, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(1)]).unwrap();
    s.call(Outcome::Cards(strs(&[
        attacker, energy, energy, energy, energy, energy, energy,
    ])))
    .unwrap();
    if known {
        s.call(Outcome::Cards(strs(&[
            MEWTWO, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC,
        ])))
        .unwrap();
    }
    for player in [0, 1] {
        if !known && player == 1 {
            break;
        }
        let first = s.state().players[player].hand[0];
        s.submit(Command::PlaceStart {
            active: Some(first),
            bench: vec![],
        })
        .unwrap();
    }
    s.call(Outcome::Cards(strs(&[energy; 6]))).unwrap();
    if known {
        s.call(Outcome::Cards(strs(&[PSYCHIC; 6]))).unwrap();
        s.call(Outcome::Cards(strs(&[PSYCHIC]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
    }
    s.call(Outcome::Cards(strs(&[energy]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    let card = s.state().players[0].hand[1];
    let onto = active(&s, 0);
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
    s
}

fn mewtwo(s: &Session) -> Id {
    let id = active(s, 1);
    assert_eq!(s.state().print_of(id), Some(MEWTWO));
    id
}

/// The changes of the attack action that the first attack writes.
fn attack_changes(s: &mut Session) -> Vec<ChangeKind> {
    let at = s.record().nodes.len();
    s.submit(Command::Attack { attack: 0 }).unwrap();
    let errors = game::check(s.record());
    assert!(errors.is_empty(), "{errors:?}");
    s.record().nodes[at]
        .action
        .changes
        .iter()
        .map(|c| c.kind.clone())
        .collect()
}

#[test]
fn sneasels_claw_slash_does_40_to_mewtwo_through_darkness_weakness() {
    let cards = common::cards();
    let mut s = your_turn_1(
        &cards,
        SNEASEL,
        DARKNESS,
        Opponent::Deck(vec![(MEWTWO.into(), 4), (PSYCHIC.into(), 56)]),
    );
    let mewtwo = mewtwo(&s);
    assert_eq!(
        attack_changes(&mut s),
        vec![ChangeKind::Damage {
            pokemon: mewtwo,
            amount: 40
        }]
    );
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 4);
}

#[test]
fn meditites_beat_does_0_to_mewtwo_through_fighting_resistance_and_places_no_counters() {
    let cards = common::cards();
    let mut s = your_turn_1(
        &cards,
        MEDITITE,
        FIGHTING,
        Opponent::Deck(vec![(MEWTWO.into(), 4), (PSYCHIC.into(), 56)]),
    );
    mewtwo(&s);
    assert_eq!(attack_changes(&mut s), vec![]);
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
}

#[test]
fn gligars_poison_jab_does_0_to_mewtwo_through_fighting_resistance_and_still_poisons_it() {
    let cards = common::cards();
    let mut s = your_turn_1(
        &cards,
        GLIGAR,
        FIGHTING,
        Opponent::Deck(vec![(MEWTWO.into(), 4), (PSYCHIC.into(), 56)]),
    );
    let mewtwo = mewtwo(&s);
    assert_eq!(
        attack_changes(&mut s),
        vec![ChangeKind::Condition {
            pokemon: mewtwo,
            add: Some(ConditionKind::Poisoned),
            remove: None
        }]
    );
    // The attack placed none: the 1 is Pokémon Checkup's, for Poisoned.
    let defender = s.state().players[1].active.as_ref().unwrap();
    assert_eq!(defender.counters, 1);
    assert!(defender.conditions.poisoned);
}

#[test]
fn damage_against_the_placeholder_is_the_base_damage() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, SNEASEL, DARKNESS, Opponent::Passive);
    let placeholder = active(&s, 1);
    assert_eq!(
        attack_changes(&mut s),
        vec![ChangeKind::Damage {
            pokemon: placeholder,
            amount: 20
        }]
    );
}
