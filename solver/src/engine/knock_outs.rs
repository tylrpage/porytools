//! The check ladder after every complete action (ticket M8 01, `docs/engine.md`, "Knock Outs,
//! prizes and attacks (M8)"): an attack that brings the opponent's Active to its HP Knocks it
//! Out, its attacker takes the Prize cards owed (a chance over their whole prize set, callable),
//! the opponent promotes, and only then the turn ends. Expected values from the Mega Lucario
//! sample log (`solver/tests/fixtures/live/mlucario-ceruledge.txt`): "Player's Mega Lucario ex
//! used Mega Brave on Opponent's Ceruledge ex for 270 damage. / Opponent's Ceruledge ex was
//! Knocked Out! / Player took 2 Prize cards. / Hariyama was added to Player's hand. / Riolu was
//! added to Player's hand. / Opponent's Moltres is now in the Active Spot." The rulebook:
//! a player who takes their last Prize card wins.

use crate::cards::testing::*;
use crate::engine::{ChanceKind, Command, Outcome, Pause, Session};
use crate::game::Id;
use crate::game::action::{ActionKind, ChangeKind, EndReason, Loc, Zone};
use crate::game::record::Contents;

const RIOLU: &str = "ASC-112"; // 80 HP
const MEGA_LUCARIO_EX: &str = "ASC-113"; // Mega Brave {F}{F}: 270
const HARIYAMA: &str = "MEG-73"; // Stage 1 from Makuhita, 150 HP
const MAKUHITA: &str = "MEG-72"; // 80 HP
const FIGHTING: &str = "MEE-14";
const CHARCADET: &str = "PFL-19";
const CERULEDGE_EX: &str = "SSP-36"; // 270 HP, Weakness Water
const MOLTRES: &str = "30C-11";
const FIRE: &str = "MEE-2";

const MEGA_BRAVE: u8 = 1;

fn kinds(s: &Session, from: usize) -> Vec<ActionKind> {
    s.record().nodes[from..]
        .iter()
        .map(|n| n.action.kind.clone())
        .collect()
}

fn active(s: &Session, player: usize) -> Id {
    s.state().players[player].active.as_ref().unwrap().stack[0]
}

/// The log's board: your Mega Lucario ex Active with {F}{F}, against Ceruledge ex Active with
/// Moltres on the Bench, at your turn 2's commands before Mega Brave. Your prizes are Hariyama,
/// Riolu and 4 Fighting Energy.
fn before_mega_brave() -> Session<'static> {
    let yours: Contents = vec![
        (RIOLU.into(), 4),
        (MEGA_LUCARIO_EX.into(), 4),
        (HARIYAMA.into(), 4),
        (FIGHTING.into(), 48),
    ];
    let theirs: Contents = vec![
        (CHARCADET.into(), 4),
        (CERULEDGE_EX.into(), 4),
        (MOLTRES.into(), 4),
        (FIRE.into(), 48),
    ];
    let mut s = against(
        1,
        Side {
            deck: yours,
            hand: &[
                RIOLU,
                MEGA_LUCARIO_EX,
                FIGHTING,
                FIGHTING,
                FIGHTING,
                FIGHTING,
                FIGHTING,
            ],
            bench: 0,
            prizes: &[HARIYAMA, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING],
            draw: FIGHTING,
        },
        Side {
            deck: theirs,
            hand: &[CHARCADET, MOLTRES, CERULEDGE_EX, FIRE, FIRE, FIRE, FIRE],
            bench: 1,
            prizes: &[FIRE; 6],
            draw: FIRE,
        },
    );
    let riolu = active(&s, 0);
    let card = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy { card, onto: riolu }).unwrap();
    s.submit(Command::EndTurn).unwrap();
    // Their turn: Charcadet evolves into Ceruledge ex.
    s.call(Outcome::Cards(prints(&[FIRE]))).unwrap();
    let charcadet = active(&s, 1);
    let ceruledge = s.state().players[1]
        .hand
        .iter()
        .copied()
        .find(|&id| s.state().print_of(id) == Some(CERULEDGE_EX))
        .unwrap();
    s.submit(Command::Evolve {
        card: ceruledge,
        onto: charcadet,
    })
    .unwrap();
    s.submit(Command::EndTurn).unwrap();
    // Your turn: Riolu evolves into Mega Lucario ex, a second {F}.
    s.call(Outcome::Cards(prints(&[FIGHTING]))).unwrap();
    let card = in_hand(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: riolu }).unwrap();
    let card = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy { card, onto: riolu }).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

#[test]
fn mega_brave_knocks_out_ceruledge_ex_you_take_2_prizes_they_promote_then_the_turn_ends() {
    let mut s = before_mega_brave();
    let ceruledge = active(&s, 1);
    let moltres = s.state().players[1].bench[0].stack[0];
    let at = s.record().nodes.len();
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();

    // Which 2 of your 6 prizes you take is chance over the whole prize set.
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(chance.kind, ChanceKind::TakePrizes { player: 0, count: 2 });
    let log = Outcome::Cards(prints(&[HARIYAMA, RIOLU]));
    // 1 of the 15 pairs of the 6 prizes.
    assert!((chance.probability(&log) - 1.0 / 15.0).abs() < 1e-12);
    s.call(log).unwrap();

    let after = kinds(&s, at);
    assert!(
        matches!(
            after[0],
            ActionKind::Attack {
                attack: MEGA_BRAVE,
                ..
            }
        ),
        "{after:?}"
    );
    assert_eq!(
        after[1..5],
        [
            ActionKind::KnockOut { pokemon: ceruledge },
            ActionKind::TakePrizes { player: 0, count: 2 },
            ActionKind::Promote {
                player: 1,
                pokemon: moltres
            },
            ActionKind::EndTurn { player: 0 },
        ]
    );
    assert_eq!(
        s.record().nodes[at].action.changes[0].kind,
        ChangeKind::Damage {
            pokemon: ceruledge,
            amount: 270
        }
    );
    let me = &s.state().players[0];
    assert_eq!(me.prizes.len(), 4);
    assert_eq!(in_hand(&s, HARIYAMA).len(), 1);
    assert_eq!(in_hand(&s, RIOLU).len(), 1);
    assert!(s.state().players[1].discard.contains(&ceruledge));
    assert_eq!(active(&s, 1), moltres);
    assert_checks(&s);
}

#[test]
fn rolled_prizes_come_from_the_prize_set() {
    let mut s = before_mega_brave();
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();
    s.roll().unwrap();
    let taken = &s
        .record()
        .nodes
        .iter()
        .find(|n| matches!(n.action.kind, ActionKind::TakePrizes { .. }))
        .unwrap()
        .action
        .changes;
    let ChangeKind::Move { cards, .. } = &taken[0].kind else {
        panic!("{taken:?}");
    };
    assert_eq!(cards.len(), 2);
    assert_eq!(s.state().players[0].prizes.len(), 4);
    assert_checks(&s);
}

#[test]
fn taking_your_last_prize_card_wins_before_they_promote() {
    let s = before_mega_brave();
    // 4 of your prizes moved to your hand by hand: 2 left, Hariyama and Riolu.
    let prizes: Vec<Id> = s.state().players[0]
        .prizes
        .iter()
        .copied()
        .filter(|&id| s.state().print_of(id) == Some(FIGHTING))
        .collect();
    let mut s = with_changes(
        &s,
        vec![ChangeKind::Move {
            cards: prizes,
            to: Loc {
                zone: Zone::Hand,
                player: Some(0),
            },
        }],
    );
    let ceruledge = active(&s, 1);
    let at = s.record().nodes.len();
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();
    // Both left are taken: one outcome, no pause.
    assert_eq!(s.pause(), &Pause::Ended);
    assert_eq!(
        kinds(&s, at + 1),
        [
            ActionKind::KnockOut { pokemon: ceruledge },
            ActionKind::TakePrizes { player: 0, count: 2 },
            ActionKind::EndGame {
                winner: Some(0),
                reason: EndReason::Prizes
            },
        ]
    );
    assert_checks(&s);
}

#[test]
fn a_mega_pokemon_ex_knocked_out_at_checkup_gives_3_prizes() {
    use crate::game::action::ConditionKind;
    let hand = [
        RIOLU,
        MAKUHITA,
        MEGA_LUCARIO_EX,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let deck = vec![
        (RIOLU.into(), 4),
        (MAKUHITA.into(), 4),
        (MEGA_LUCARIO_EX.into(), 4),
        (FIGHTING.into(), 48),
    ];
    let mut s = your_turn_1(deck, &hand, 1, &[FIGHTING; 6], FIGHTING);
    next_turn(&mut s, FIGHTING);
    let riolu = active(&s, 0);
    let card = in_hand(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: riolu }).unwrap();
    // 330 damage and Poisoned: the Checkup's counter brings it to its 340 HP.
    let s = with_damage(&s, riolu, 330);
    let mut s = with_conditions(&s, riolu, &[ConditionKind::Poisoned]);
    let at = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();
    assert!(
        kinds(&s, at).contains(&ActionKind::TakePrizes { player: 1, count: 3 }),
        "{:?}",
        kinds(&s, at)
    );
    assert_eq!(s.state().players[1].prizes.len(), 3);
    assert_checks(&s);
}

#[test]
fn a_played_card_that_brings_a_pokemon_to_its_hp_knocks_it_out_once_it_has_resolved() {
    // Hariyama (150 HP) with 100 damage devolves into Makuhita (80 HP): Knocked Out after the
    // Devolve Item's `playCard`, not during it.
    let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[], &[HARIYAMA, DEVOLVE_ITEM]);
    next_turn(&mut s, MAKUHITA);
    let makuhita = active(&s, 0);
    let card = in_hand(&s, HARIYAMA)[0];
    s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
    let mut s = with_damage(&s, makuhita, 100);
    assert_eq!(active(&s, 0), makuhita, "150 HP holds 100 damage");
    let at = s.record().nodes.len();
    let card = in_hand(&s, DEVOLVE_ITEM)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    if let Pause::Choice(choice) = s.pause().clone() {
        s.answer(&[choice.options[0].clone()]).unwrap();
    }
    let after = kinds(&s, at);
    assert!(matches!(after[0], ActionKind::PlayCard { .. }), "{after:?}");
    assert_eq!(after[1], ActionKind::KnockOut { pokemon: makuhita });
    // The passive opponent's prize, unknown to everyone, taken without a pause.
    assert_eq!(after[2], ActionKind::TakePrizes { player: 1, count: 1 });
    assert!(matches!(after[3], ActionKind::Promote { player: 0, .. }));
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(&s);
}

#[test]
fn the_placeholder_pokemon_takes_damage_and_is_never_knocked_out() {
    // Riolu's Accelerating Stab {F}: 30 onto the passive opponent's placeholder, on top of
    // 1000 damage already there.
    let s = attacker_ready(RIOLU, FIGHTING, 1);
    let placeholder = active(&s, 1);
    let mut s = with_damage(&s, placeholder, 1000);
    assert_eq!(active(&s, 1), placeholder);
    s.submit(Command::Attack { attack: 0 }).unwrap();
    s.call(Outcome::Cards(prints(&[FIGHTING]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(active(&s, 1), placeholder);
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 103);
    assert!(
        !s.record()
            .nodes
            .iter()
            .any(|n| matches!(n.action.kind, ActionKind::KnockOut { .. }))
    );
    assert_checks(&s);
}

#[test]
fn from_your_view_the_face_down_prizes_you_take_are_a_chance_over_what_you_knew() {
    // Before your first search, your 6 prizes are any 6 of the 51 cards you haven't seen:
    // 3 Riolu, 3 Mega Lucario ex, 4 Hariyama and 41 Fighting Energy.
    let mut s = as_you_saw_it(&before_mega_brave(), 0);
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(chance.kind, ChanceKind::TakePrizes { player: 0, count: 2 });
    let log = Outcome::Cards(prints(&[HARIYAMA, RIOLU]));
    let pairs = 51.0 * 50.0 / 2.0;
    assert!((chance.probability(&log) - 4.0 * 3.0 / pairs).abs() < 1e-12);
    let total: f64 = chance.outcomes().iter().map(|(_, p)| p).sum();
    assert!((total - 1.0).abs() < 1e-9);
    s.call(log).unwrap();
    // Revealed to you as you take them, as the importer writes a prize the log names.
    assert_eq!(in_hand(&s, HARIYAMA).len(), 1);
    assert_eq!(in_hand(&s, RIOLU).len(), 1);
    assert_eq!(s.state().players[0].prizes.len(), 4);
    assert_checks(&s);
}

#[test]
fn taken_unseen_your_prizes_go_to_your_hand_as_unknown_cards_without_a_pause() {
    let mut s = as_you_saw_it(&before_mega_brave(), 0);
    s.take_prizes_unseen();
    let hand = s.state().players[0].hand.len();
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();
    assert!(!matches!(s.pause(), Pause::Chance(c) if matches!(c.kind, ChanceKind::TakePrizes { .. })));
    let me = &s.state().players[0];
    assert_eq!(me.prizes.len(), 4);
    assert_eq!(me.hand.len(), hand + 2);
    let unknown = me
        .hand
        .iter()
        .filter(|&&id| s.state().print_of(id).is_none())
        .count();
    assert_eq!(unknown, 2);
    assert_checks(&s);
}

#[test]
fn taken_unseen_from_a_partly_known_prize_set_the_face_down_prizes_go_first() {
    // One of your 6 prizes filled in, 5 face down: the 2 prizes Mega Brave owes are face-down
    // ones, to your hand as unknown cards; the known prize stays in your prizes. Before, a
    // prize set known only in part stopped the session.
    let mut s = as_you_saw_it(&before_mega_brave(), 1);
    let known = s.state().players[0].prizes[0];
    assert!(s.state().print_of(known).is_some());
    s.take_prizes_unseen();
    let hand = s.state().players[0].hand.len();
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();
    assert!(!matches!(s.pause(), Pause::Stopped(_)), "{:?}", s.pause());
    let me = &s.state().players[0];
    assert_eq!(me.prizes.len(), 4);
    assert!(me.prizes.contains(&known));
    assert_eq!(me.hand.len(), hand + 2);
    let unknown = me
        .hand
        .iter()
        .filter(|&&id| s.state().print_of(id).is_none())
        .count();
    assert_eq!(unknown, 2);
    assert_checks(&s);
}

#[test]
fn writes_the_knock_out_sample_for_the_replay_page() {
    // The Mega Brave Knock Out as an engine record: a sample on the replay page
    // (`web/src/game/samples.ts`), kept current by this test.
    let mut s = before_mega_brave();
    s.submit(Command::Attack { attack: MEGA_BRAVE }).unwrap();
    s.call(Outcome::Cards(prints(&[HARIYAMA, RIOLU]))).unwrap();
    assert_checks(&s);
    let json = serde_json::to_string_pretty(
        &serde_json::from_str::<serde_json::Value>(&s.record().to_json()).unwrap(),
    )
    .unwrap()
        + "\n";
    let path = format!(
        "{}/tests/fixtures/engine-knock-out.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
        std::fs::write(&path, json).unwrap();
    }
}
