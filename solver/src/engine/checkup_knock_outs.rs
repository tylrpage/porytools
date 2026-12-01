//! Knock Outs from Pokémon Checkup (ticket M6 14, `docs/engine.md`, "The loop", check ladder
//! rungs 2, 3, 4 and 6): after the Checkup block, every Pokémon with damage at least its HP is
//! Knocked Out (it and its attached cards to the discard pile), its owner's opponent takes
//! their Prize cards (2 for a Pokémon ex), then the win check, then promoting. Through the
//! engine's seam, against the passive opponent, whose prizes no one sees.

use crate::cards::testing::*;
use crate::engine::{Command, Pause, Pick, Session};
use crate::game::action::{ActionKind, ChangeKind, ConditionKind, EndReason, Zone};

const RIOLU: &str = "MEG-76"; // 80 HP
const MAKUHITA: &str = "MEG-72"; // 80 HP
const FIGHTING: &str = "MEE-14";

fn deck() -> Vec<(String, u32)> {
    vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)]
}

/// Riolu Active, Poisoned with `damage`, `bench` Makuhita on the Bench, at your turn 1's
/// commands with a Fighting Energy attached to Riolu.
fn poisoned_riolu(damage: u32, bench: usize) -> Session<'static> {
    let hand = [RIOLU, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1(deck(), &hand, bench, &[FIGHTING; 6], FIGHTING);
    let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
    let energy = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy {
        card: energy,
        onto: riolu,
    })
    .unwrap();
    let s = with_damage(&s, riolu, damage);
    with_conditions(&s, riolu, &[ConditionKind::Poisoned])
}

fn kinds(s: &Session, from: usize) -> Vec<ActionKind> {
    s.record().nodes[from..]
        .iter()
        .map(|n| n.action.kind.clone())
        .collect()
}

#[test]
fn a_poisoned_pokemon_reaching_its_hp_at_checkup_is_knocked_out_and_the_opponent_takes_a_prize() {
    let mut s = poisoned_riolu(70, 1);
    let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
    let energy = s.state().players[0].active.as_ref().unwrap().attached[0];
    let makuhita = s.state().players[0].bench[0].stack[0];
    let at = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();

    let after = kinds(&s, at);
    assert_eq!(
        after[..5],
        [
            ActionKind::EndTurn { player: 0 },
            ActionKind::Checkup,
            ActionKind::KnockOut { pokemon: riolu },
            ActionKind::TakePrizes { player: 1, count: 1 },
            ActionKind::Promote {
                player: 0,
                pokemon: makuhita
            },
        ]
    );
    let me = &s.state().players[0];
    assert!(me.discard.contains(&riolu) && me.discard.contains(&energy));
    assert_eq!(me.active.as_ref().unwrap().stack[0], makuhita);
    let them = &s.state().players[1];
    assert_eq!(them.prizes.len(), 5);
    // Their turn: a draw from the 46 cards left in their deck, then 1 in hand more.
    assert_eq!(them.hand.len(), 7 + 1 + 1);
    assert_checks(&s);
}

#[test]
fn a_pokemon_below_its_hp_after_checkup_stays_in_play() {
    // 50 damage, then a counter at the Checkup after your turn and another after theirs: 70.
    let mut s = poisoned_riolu(50, 1);
    let at = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();
    assert!(
        !kinds(&s, at)
            .iter()
            .any(|k| matches!(k, ActionKind::KnockOut { .. }))
    );
    assert_eq!(s.state().players[0].active.as_ref().unwrap().counters, 7);
}

#[test]
fn with_several_benched_pokemon_you_choose_which_to_promote() {
    let mut s = poisoned_riolu(70, 2);
    s.submit(Command::EndTurn).unwrap();
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(choice.player, 0);
    assert_eq!(choice.options.len(), 2);
    let Pick::Card(pick) = choice.options[1] else {
        panic!()
    };
    s.answer(&[Pick::Card(pick)]).unwrap();
    assert_eq!(s.state().players[0].active.as_ref().unwrap().stack[0], pick);
}

#[test]
fn with_no_pokemon_left_after_the_knock_out_you_lose() {
    let mut s = poisoned_riolu(70, 0);
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.pause(), &Pause::Ended);
    let last = s.record().nodes.last().unwrap();
    assert_eq!(
        last.action.kind,
        ActionKind::EndGame {
            winner: Some(1),
            reason: EndReason::NoPokemon
        }
    );
    assert_checks(&s);
}

#[test]
fn taking_the_last_prize_wins_the_game() {
    // The opponent has 1 prize left (5 moved to their hand by hand): Riolu's Knock Out gives
    // them their last, and they win before you'd promote.
    let s = poisoned_riolu(70, 1);
    let prizes: Vec<_> = s.state().players[1].prizes[..5].to_vec();
    let mut s = with_changes(
        &s,
        vec![ChangeKind::Move {
            cards: prizes,
            to: crate::game::action::Loc {
                zone: Zone::Hand,
                player: Some(1),
            },
        }],
    );
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.pause(), &Pause::Ended);
    let last = s.record().nodes.last().unwrap();
    assert_eq!(
        last.action.kind,
        ActionKind::EndGame {
            winner: Some(1),
            reason: EndReason::Prizes
        }
    );
    assert_checks(&s);
}
