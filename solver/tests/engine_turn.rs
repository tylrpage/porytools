//! Turns against the passive opponent (ticket M4 03): the draw for turn, playing Basics to
//! the Bench, the once-per-turn Energy attachment, a vanilla attack, and ending the turn.
//! Through the engine's seams: a record node plus a command gives actions or a rejection
//! with its reason. Every record the engine writes passes `check`.

mod common;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{ChanceKind, Command, Opponent, Outcome, Pause, Pick, Reason, Session};
use porytools_solver::game::action::{ActionKind, ChangeKind, Coin, EndReason};
use porytools_solver::game::queries::energy_attached_this_turn;
use porytools_solver::game::record::Contents;
use porytools_solver::game::{self, Id, Player, Record};

const SPRIGATITO_EX: &str = "PR-SV-87";
const MAKUHITA: &str = "MEG-72";
const LUNATONE: &str = "MEG-74";
const GRASS: &str = "MEE-1";
const FIGHTING: &str = "MEE-14";
const ULTRA_BALL: &str = "MEG-131";

/// A test deck: two kinds of Basics with vanilla attacks, two Energy types, and filler.
fn deck() -> Contents {
    vec![
        (SPRIGATITO_EX.into(), 4),
        (MAKUHITA.into(), 4),
        (LUNATONE.into(), 4),
        (GRASS.into(), 12),
        (FIGHTING.into(), 12),
        (ULTRA_BALL.into(), 24),
    ]
}

fn strs(prints: &[&str]) -> Vec<String> {
    prints.iter().map(|p| p.to_string()).collect()
}

fn assert_checks(record: &Record) {
    let errors = game::check(record);
    assert!(errors.is_empty(), "{errors:?}");
}

/// A session at the draw for your first turn: player 0 wins the coin flip and `first` goes
/// first; your opening hand is `hand` and the first card in it is your Active, with no
/// Bench. If the passive opponent goes first, their turn 1 has been played.
fn first_draw<'c>(cards: &'c Cards, hand: &[&str], first: Player) -> Session<'c> {
    let mut s = Session::new_game(cards, deck(), Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(first)]).unwrap();
    s.call(Outcome::Cards(strs(hand))).unwrap();
    let active = s.state().players[0].hand[0];
    s.submit(Command::PlaceStart {
        active: Some(active),
        bench: vec![],
    })
    .unwrap();
    s.roll().unwrap(); // your prizes
    s
}

/// The kinds of the record's nodes from `from` on.
fn kinds_from(s: &Session, from: usize) -> Vec<ActionKind> {
    s.record().nodes[from..]
        .iter()
        .map(|n| n.action.kind.clone())
        .collect()
}

fn drawn(s: &Session, node: usize) -> Vec<Option<String>> {
    s.record().nodes[node]
        .action
        .changes
        .iter()
        .flat_map(|c| match &c.kind {
            ChangeKind::Draw { cards, .. } => cards.iter().map(|c| c.card.clone()).collect(),
            _ => Vec::new(),
        })
        .collect()
}

const HAND: [&str; 7] = [
    SPRIGATITO_EX,
    MAKUHITA,
    GRASS,
    GRASS,
    FIGHTING,
    ULTRA_BALL,
    ULTRA_BALL,
];

#[test]
fn going_first_you_draw_for_your_first_turn() {
    let cards = common::cards();
    let mut s = first_draw(&cards, &HAND, 0);
    assert_eq!(
        s.pause(),
        &Pause::Chance(porytools_solver::engine::Chance {
            kind: ChanceKind::Cards { player: 0, count: 1 },
            pool: s.state().players[0].deck.contents.clone().unwrap(),
            unknown: None,
        })
    );
    let before = s.record().nodes.len();
    s.call(Outcome::Cards(strs(&[LUNATONE]))).unwrap();
    assert_eq!(kinds_from(&s, before), vec![ActionKind::StartTurn { player: 0 }]);
    assert_eq!(drawn(&s, before), vec![Some(LUNATONE.to_string())]);
    assert_eq!(s.state().turn, 1);
    // 7 dealt, 1 placed as the Active, 1 drawn.
    assert_eq!(s.state().players[0].hand.len(), 7);
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(s.record());
}

#[test]
fn the_passive_opponent_draws_then_ends_their_turn() {
    let cards = common::cards();
    let mut s = first_draw(&cards, &HAND, 0);
    s.call(Outcome::Cards(strs(&[LUNATONE]))).unwrap();
    let before = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(
        kinds_from(&s, before),
        vec![
            ActionKind::EndTurn { player: 0 },
            ActionKind::StartTurn { player: 1 },
            ActionKind::EndTurn { player: 1 },
        ]
    );
    // One unknown card for their draw for turn.
    assert_eq!(drawn(&s, before + 1), vec![None]);
    let them = &s.state().players[1];
    assert_eq!((them.hand.len(), them.deck.size()), (8, 45));
    // Then your turn 2 starts with its draw.
    assert_eq!(s.state().turn, 3);
    assert!(matches!(
        s.pause(),
        Pause::Chance(c) if c.kind == ChanceKind::Cards { player: 0, count: 1 }
    ));
    assert_checks(s.record());
}

#[test]
fn going_second_the_passive_opponent_takes_turn_1_and_you_draw_for_yours() {
    let cards = common::cards();
    let s = first_draw(&cards, &HAND, 1);
    let kinds: Vec<ActionKind> = s.record().nodes.iter().map(|n| n.action.kind.clone()).collect();
    let reveal = kinds.iter().position(|k| *k == ActionKind::RevealStart).unwrap();
    assert_eq!(
        kinds[reveal + 1..],
        [
            ActionKind::StartTurn { player: 1 },
            ActionKind::EndTurn { player: 1 },
        ]
    );
    assert_eq!(s.state().turn, 2);
    assert!(matches!(
        s.pause(),
        Pause::Chance(c) if c.kind == ChanceKind::Cards { player: 0, count: 1 }
    ));
}

/// Your hand's cards of a print, in hand order.
fn in_hand(s: &Session, print: &str) -> Vec<Id> {
    let state = s.state();
    state.players[0]
        .hand
        .iter()
        .copied()
        .filter(|id| state.print_of(*id) == Some(print))
        .collect()
}

/// At your turn 1's commands, going first, after drawing `draw`.
fn your_turn_1<'c>(cards: &'c Cards, hand: &[&str], draw: &str) -> Session<'c> {
    let mut s = first_draw(cards, hand, 0);
    s.call(Outcome::Cards(strs(&[draw]))).unwrap();
    s
}

#[test]
fn playing_a_basic_puts_it_onto_the_bench() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    let makuhita = in_hand(&s, MAKUHITA)[0];
    let before = s.record().nodes.len();
    s.submit(Command::PlayBasic { card: makuhita }).unwrap();
    assert_eq!(
        kinds_from(&s, before),
        vec![ActionKind::PlayBasic {
            player: 0,
            card: makuhita
        }]
    );
    let bench = &s.state().players[0].bench;
    assert_eq!(bench.len(), 1);
    assert_eq!(bench[0].stack, vec![makuhita]);
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(s.record());
}

#[test]
fn a_card_that_is_not_a_basic_pokemon_cannot_be_benched() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    let grass = in_hand(&s, GRASS)[0];
    assert_eq!(
        s.submit(Command::PlayBasic { card: grass }),
        Err(Reason::NotBasic)
    );
    let active = s.state().players[0].active.as_ref().unwrap().stack[0];
    assert_eq!(
        s.submit(Command::PlayBasic { card: active }),
        Err(Reason::NotInHand)
    );
}

#[test]
fn a_sixth_benched_pokemon_is_rejected() {
    let cards = common::cards();
    let basics = [
        SPRIGATITO_EX,
        SPRIGATITO_EX,
        SPRIGATITO_EX,
        MAKUHITA,
        MAKUHITA,
        MAKUHITA,
        LUNATONE,
    ];
    let mut s = your_turn_1(&cards, &basics, LUNATONE);
    let hand = s.state().players[0].hand.clone();
    assert_eq!(hand.len(), 7);
    for &card in &hand[..5] {
        s.submit(Command::PlayBasic { card }).unwrap();
    }
    let before = s.record().nodes.len();
    assert_eq!(
        s.submit(Command::PlayBasic { card: hand[5] }),
        Err(Reason::BenchFull)
    );
    assert_eq!(
        s.record().nodes.len(),
        before,
        "a rejected command writes nothing"
    );
    assert_eq!(s.state().players[0].bench.len(), 5);
}

fn active(s: &Session, player: Player) -> Id {
    s.state().players[player as usize].active.as_ref().unwrap().stack[0]
}

#[test]
fn attaching_an_energy_from_hand_puts_it_on_the_pokemon() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    let sprigatito = active(&s, 0);
    let grass = in_hand(&s, GRASS)[0];
    let before = s.record().nodes.len();
    s.submit(Command::AttachEnergy {
        card: grass,
        onto: sprigatito,
    })
    .unwrap();
    assert_eq!(
        kinds_from(&s, before),
        vec![ActionKind::AttachEnergy {
            player: 0,
            card: grass,
            onto: sprigatito
        }]
    );
    assert_eq!(
        s.state().players[0].active.as_ref().unwrap().attached,
        vec![grass]
    );
    assert!(!s.state().players[0].hand.contains(&grass));
    assert_checks(s.record());
}

#[test]
fn a_second_energy_attachment_in_a_turn_is_rejected() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    let makuhita = in_hand(&s, MAKUHITA)[0];
    s.submit(Command::PlayBasic { card: makuhita }).unwrap();
    let grass = in_hand(&s, GRASS);
    s.submit(Command::AttachEnergy {
        card: grass[0],
        onto: makuhita,
    })
    .unwrap();
    // Onto the same Pokémon or another, it's still the turn's one attachment.
    for onto in [makuhita, active(&s, 0)] {
        assert_eq!(
            s.submit(Command::AttachEnergy { card: grass[1], onto }),
            Err(Reason::EnergyAlreadyAttached)
        );
    }
}

#[test]
fn energy_attached_this_turn_is_counted_per_turn_and_player() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    assert!(!energy_attached_this_turn(s.state(), 0));
    let grass = in_hand(&s, GRASS);
    let onto = active(&s, 0);
    s.submit(Command::AttachEnergy { card: grass[0], onto }).unwrap();
    assert!(energy_attached_this_turn(s.state(), 0));
    assert!(!energy_attached_this_turn(s.state(), 1));
    // Your next turn: a new attachment.
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[GRASS]))).unwrap();
    assert!(!energy_attached_this_turn(s.state(), 0));
    s.submit(Command::AttachEnergy { card: grass[1], onto }).unwrap();
    assert_eq!(s.state().players[0].active.as_ref().unwrap().attached.len(), 2);
}

#[test]
fn only_an_energy_card_can_be_attached_and_only_to_your_pokemon_in_play() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    let onto = active(&s, 0);
    let ball = in_hand(&s, ULTRA_BALL)[0];
    let makuhita = in_hand(&s, MAKUHITA)[0];
    let grass = in_hand(&s, GRASS)[0];
    assert_eq!(
        s.submit(Command::AttachEnergy { card: ball, onto }),
        Err(Reason::NotEnergy)
    );
    // Makuhita is in the hand, not in play; the placeholder is the opponent's.
    assert_eq!(
        s.submit(Command::AttachEnergy {
            card: grass,
            onto: makuhita
        }),
        Err(Reason::NotInPlay)
    );
    assert_eq!(
        s.submit(Command::AttachEnergy {
            card: grass,
            onto: active(&s, 1)
        }),
        Err(Reason::NotInPlay)
    );
}

/// At your turn 1's commands going second (global turn 2), after drawing `draw`.
fn your_turn_1_going_second<'c>(cards: &'c Cards, hand: &[&str], draw: &str) -> Session<'c> {
    let mut s = first_draw(cards, hand, 1);
    s.call(Outcome::Cards(strs(&[draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

fn attach(s: &mut Session, print: &str) {
    let card = in_hand(s, print)[0];
    let onto = active(s, 0);
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
}

#[test]
fn sprigatito_ex_scratch_puts_20_damage_on_the_placeholder_and_the_turn_ends() {
    let cards = common::cards();
    // Scratch costs {C}: the Fighting Energy pays it.
    let mut s = your_turn_1_going_second(&cards, &HAND, LUNATONE);
    attach(&mut s, FIGHTING);
    let sprigatito = active(&s, 0);
    let placeholder = active(&s, 1);
    let before = s.record().nodes.len();
    s.submit(Command::Attack { attack: 0 }).unwrap();

    let attack = &s.record().nodes[before].action;
    assert_eq!(
        attack.kind,
        ActionKind::Attack {
            player: 0,
            pokemon: sprigatito,
            attack: 0,
            from: None
        }
    );
    assert_eq!(
        attack.changes.iter().map(|c| c.kind.clone()).collect::<Vec<_>>(),
        vec![ChangeKind::Damage {
            pokemon: placeholder,
            amount: 20
        }]
    );
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 2);
    // Attacking ends the turn; the passive opponent takes theirs; you draw for your turn 2.
    assert_eq!(
        kinds_from(&s, before + 1),
        vec![
            ActionKind::EndTurn { player: 0 },
            ActionKind::StartTurn { player: 1 },
            ActionKind::EndTurn { player: 1 },
        ]
    );
    assert!(matches!(
        s.pause(),
        Pause::Chance(c) if c.kind == ChanceKind::Cards { player: 0, count: 1 }
    ));
    assert_checks(s.record());
}

/// `record` cut after node `last`, plus a Knock Out of `pokemon` (as an imported record
/// writes one after the attack or the Checkup that caused it), reopened after it.
fn with_knock_out_after<'c>(cards: &'c Cards, record: &Record, last: usize, pokemon: Id) -> Session<'c> {
    let mut record = record.clone();
    record.nodes.truncate(last + 1);
    record.nodes.push(game::record::Node {
        parent: None,
        label: None,
        called: false,
        action: std::sync::Arc::new(game::Action {
            kind: ActionKind::KnockOut { pokemon },
            changes: vec![],
            note: Default::default(),
        }),
    });
    Session::at(cards, record, Some(last + 1), Some(1), 1).unwrap()
}

#[test]
fn actions_recorded_after_an_attack_still_end_the_attackers_turn() {
    let cards = common::cards();
    let mut s = your_turn_1_going_second(&cards, &HAND, LUNATONE);
    attach(&mut s, FIGHTING);
    let placeholder = active(&s, 1);
    let attack = s.record().nodes.len();
    s.submit(Command::Attack { attack: 0 }).unwrap();

    let s = with_knock_out_after(&cards, s.record(), attack, placeholder);
    assert_eq!(
        kinds_from(&s, attack + 2),
        vec![
            ActionKind::EndTurn { player: 0 },
            ActionKind::StartTurn { player: 1 },
            ActionKind::EndTurn { player: 1 },
        ]
    );
}

#[test]
fn actions_recorded_after_a_checkup_still_start_the_next_turn() {
    let cards = common::cards();
    let mut s = your_turn_1_going_second(&cards, &HAND, LUNATONE);
    let placeholder = active(&s, 1);
    let checkup = s.record().nodes.len();
    // A Checkup of a Poisoned Pokémon after your turn, as an imported record has it.
    s.submit(Command::EndTurn).unwrap();
    let mut record = s.record().clone();
    record.nodes.truncate(checkup + 1);
    record.nodes.push(game::record::Node {
        parent: None,
        label: None,
        called: false,
        action: std::sync::Arc::new(game::Action {
            kind: ActionKind::Checkup,
            changes: vec![],
            note: Default::default(),
        }),
    });
    let s = with_knock_out_after(&cards, &record, checkup + 1, placeholder);
    assert_eq!(
        kinds_from(&s, checkup + 3),
        vec![
            ActionKind::StartTurn { player: 1 },
            ActionKind::EndTurn { player: 1 },
        ]
    );
}

/// A known top card isn't random (M5 05): the draw for turn takes it, with no chance.
#[test]
fn the_draw_for_turn_takes_a_known_top_card_with_no_chance() {
    let cards = common::cards();
    let s = your_turn_1_going_second(&cards, &HAND, LUNATONE);
    let card = in_hand(&s, ULTRA_BALL)[0];
    let mut record = s.record().clone();
    let last = record.nodes.len() - 1;
    std::sync::Arc::make_mut(&mut record.nodes[last].action)
        .changes
        .push(game::Change {
            kind: ChangeKind::ToDeck {
                cards: vec![card],
                pos: game::action::DeckPos::Top,
            },
            note: Default::default(),
        });
    let mut s = Session::at(&cards, record, Some(last), Some(1), 1).unwrap();
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    let draw = s.record().nodes.len() - 1;
    assert_eq!(
        s.record().nodes[draw].action.kind,
        ActionKind::StartTurn { player: 0 }
    );
    assert_eq!(drawn(&s, draw), vec![Some(ULTRA_BALL.to_string())]);
    assert!(s.state().players[0].hand.contains(&card));
    assert!(s.state().players[0].deck.top.is_empty());
    assert_checks(s.record());
}

#[test]
fn going_first_attacking_on_turn_1_is_rejected() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    attach(&mut s, GRASS);
    assert_eq!(
        s.submit(Command::Attack { attack: 0 }),
        Err(Reason::FirstTurnGoingFirst)
    );
    // From your turn 2 on, it's allowed.
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[GRASS]))).unwrap();
    s.submit(Command::Attack { attack: 0 }).unwrap();
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 2);
}

#[test]
fn an_attack_whose_cost_is_not_met_is_rejected() {
    let cards = common::cards();
    // Lunatone's Power Gem costs {F}{F}.
    let hand = [
        LUNATONE, GRASS, FIGHTING, FIGHTING, ULTRA_BALL, ULTRA_BALL, ULTRA_BALL,
    ];
    let mut s = your_turn_1_going_second(&cards, &hand, ULTRA_BALL);
    assert_eq!(
        s.submit(Command::Attack { attack: 0 }),
        Err(Reason::AttackCostNotMet)
    );
    attach(&mut s, FIGHTING);
    assert_eq!(
        s.submit(Command::Attack { attack: 0 }),
        Err(Reason::AttackCostNotMet)
    );
    // Next turn, a Grass Energy doesn't pay {F}.
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[ULTRA_BALL]))).unwrap();
    attach(&mut s, GRASS);
    assert_eq!(
        s.submit(Command::Attack { attack: 0 }),
        Err(Reason::AttackCostNotMet)
    );
    // The turn after, a second Fighting Energy does: 50 damage.
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[ULTRA_BALL]))).unwrap();
    attach(&mut s, FIGHTING);
    s.submit(Command::Attack { attack: 0 }).unwrap();
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 5);
    assert_checks(s.record());
}

#[test]
fn an_attack_with_text_is_not_supported_yet_and_a_missing_attack_is_not_an_option() {
    let cards = common::cards();
    let mut s = your_turn_1_going_second(&cards, &HAND, LUNATONE);
    // Magical Leaf: "Heal 30 damage from this Pokémon."
    assert_eq!(
        s.submit(Command::Attack { attack: 1 }),
        Err(Reason::AttackUnsupported)
    );
    assert_eq!(s.submit(Command::Attack { attack: 2 }), Err(Reason::NotAnOption));
}

#[test]
fn legal_commands_list_the_turn_with_why_each_rejected_one_is_not_offered() {
    let cards = common::cards();
    let s = your_turn_1(&cards, &HAND, LUNATONE);
    let commands = s.legal_commands();
    let verdict = |cmd: Command| commands.iter().find(|(c, _)| *c == cmd).map(|(_, v)| *v);
    let makuhita = in_hand(&s, MAKUHITA)[0];
    let grass = in_hand(&s, GRASS)[0];
    let ball = in_hand(&s, ULTRA_BALL)[0];
    let onto = active(&s, 0);
    assert_eq!(verdict(Command::PlayBasic { card: makuhita }), Some(Ok(())));
    assert_eq!(
        verdict(Command::PlayBasic { card: grass }),
        Some(Err(Reason::NotBasic))
    );
    assert_eq!(verdict(Command::AttachEnergy { card: grass, onto }), Some(Ok(())));
    assert_eq!(verdict(Command::AttachEnergy { card: ball, onto }), None);
    assert_eq!(
        verdict(Command::Attack { attack: 0 }),
        Some(Err(Reason::FirstTurnGoingFirst))
    );
    assert_eq!(verdict(Command::EndTurn), Some(Ok(())));
    // Setup's command isn't offered during a turn.
    let active_none = Command::PlaceStart {
        active: None,
        bench: vec![],
    };
    assert_eq!(verdict(active_none), None);
}

#[test]
fn placing_a_start_during_a_turn_is_not_now() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, LUNATONE);
    let makuhita = in_hand(&s, MAKUHITA)[0];
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: Some(makuhita),
            bench: vec![]
        }),
        Err(Reason::NotNow)
    );
}

/// Ends every turn as soon as it can, rolling every chance, until the game is over.
fn end_every_turn(s: &mut Session) {
    loop {
        match s.pause().clone() {
            Pause::Chance(_) => s.roll().unwrap(),
            Pause::Commands(_) => s.submit(Command::EndTurn).unwrap(),
            Pause::Ended => return,
            p => panic!("{p:?}"),
        }
    }
}

#[test]
fn a_player_who_cannot_draw_for_turn_loses() {
    let cards = common::cards();
    // 20 cards: 7 in hand, 6 prizes, 7 left to draw.
    let small: Contents = vec![(MAKUHITA.into(), 4), (FIGHTING.into(), 16)];
    let mut s = Session::new_game(&cards, small, Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(0)]).unwrap();
    s.call(Outcome::Cards(strs(&[
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ])))
    .unwrap();
    let active = s.state().players[0].hand[0];
    s.submit(Command::PlaceStart {
        active: Some(active),
        bench: vec![],
    })
    .unwrap();
    end_every_turn(&mut s);

    let nodes = &s.record().nodes;
    let n = nodes.len();
    assert_eq!(nodes[n - 2].action.kind, ActionKind::StartTurn { player: 0 });
    assert!(nodes[n - 2].action.changes.is_empty(), "no card to draw");
    assert_eq!(
        nodes[n - 1].action.kind,
        ActionKind::EndGame {
            winner: Some(1),
            reason: EndReason::DeckOut
        }
    );
    assert_eq!(s.state().turn, 15);
    assert_checks(s.record());
    assert_eq!(s.submit(Command::EndTurn), Err(Reason::NotNow));
}

#[test]
fn the_passive_opponent_decks_out_too() {
    let cards = common::cards();
    let mut s = first_draw(&cards, &HAND, 1);
    end_every_turn(&mut s);
    let last = &s.record().nodes.last().unwrap().action.kind;
    assert_eq!(
        last,
        &ActionKind::EndGame {
            winner: Some(0),
            reason: EndReason::DeckOut
        }
    );
    // 46 cards after the setup, drawn on turns 1, 3, … 91; none left for turn 93.
    assert_eq!(s.state().turn, 93);
    assert_checks(s.record());
}

/// The engine Sample for the replay page: the Mega Lucario list from a real game, against
/// the passive opponent with a fixed seed, played by the scripted driver from the setup to
/// the first attack after an evolution and a retreat. Written into the fixtures as `cargo
/// test` regenerates the TS types; CI checks it's current.
#[test]
fn writes_the_engine_sample() {
    let cards = common::cards();
    let list = common::decklist(&common::read("tests/fixtures/live/mlucario-ceruledge.deck.txt"));
    // Seed 2151: going first with Solrock Active, Riolu and then Makuhita Benched. On your
    // turn 2, Riolu evolves into Mega Lucario ex, Solrock (whose attack has text) retreats
    // for Makuhita, and Makuhita uses Corkscrew Punch.
    let mut s = Session::new_game(&cards, list, Opponent::Passive, 2151);
    let kinds =
        |s: &Session| -> Vec<ActionKind> { s.record().nodes.iter().map(|n| n.action.kind.clone()).collect() };
    let position = |kinds: &[ActionKind], f: fn(&ActionKind) -> bool| kinds.iter().position(f);
    let done = |s: &Session| {
        let k = kinds(s);
        let evolve = position(&k, |a| matches!(a, ActionKind::Evolve { .. }));
        let retreat = position(&k, |a| matches!(a, ActionKind::Retreat { .. }));
        let attack = position(&k, |a| matches!(a, ActionKind::Attack { .. }));
        matches!((evolve, retreat, attack), (Some(e), Some(r), Some(a)) if e < a && r < a)
    };
    common::engine::drive_until(&mut s, done);
    assert!(done(&s), "{:?}", s.pause());
    let k = kinds(&s);
    let attack = k
        .iter()
        .position(|a| matches!(a, ActionKind::Attack { .. }))
        .unwrap();
    let retreat = &s.record().nodes[k
        .iter()
        .position(|a| matches!(a, ActionKind::Retreat { .. }))
        .unwrap()];
    assert!(
        matches!(&retreat.action.changes[..], [discard, switch]
            if matches!(discard.kind, ChangeKind::Move { .. })
                && matches!(switch.kind, ChangeKind::Switch { .. })),
        "{retreat:?}"
    );
    let attack = &s.record().nodes[attack];
    assert!(
        matches!(&attack.action.changes[..], [c] if matches!(c.kind, ChangeKind::Damage { .. })),
        "{attack:?}"
    );
    assert_checks(s.record());
    for player in [0, 1] {
        assert_checks(&game::project(s.record(), player).unwrap());
    }
    let json = serde_json::to_string_pretty(
        &serde_json::from_str::<serde_json::Value>(&s.record().to_json()).unwrap(),
    )
    .unwrap()
        + "\n";
    let path = format!("{}/tests/fixtures/engine-sample.json", env!("CARGO_MANIFEST_DIR"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
        std::fs::write(&path, json).unwrap();
    }
}
