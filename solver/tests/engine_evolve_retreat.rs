//! Evolving and retreating against the passive opponent (ticket M4 04). Through the engine's
//! seams: a record node plus a command gives actions or a rejection with its reason, and the
//! queries over the history. Every record the engine writes passes `check`.

mod common;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{
    Choice, ChoiceKind, Command, Opponent, Outcome, Pause, Pick, Reason, Session,
};
use porytools_solver::game::action::{ActionKind, Change, ChangeKind, Coin, ConditionKind, Loc, Note, Zone};
use porytools_solver::game::queries::{entered_play_turn, last_evolved_turn, retreated_this_turn};
use porytools_solver::game::record::Contents;
use porytools_solver::game::{self, Id, Player, Record};

const MAKUHITA: &str = "MEG-72";
const HARIYAMA: &str = "MEG-73";
const ABRA: &str = "MEG-54";
const KADABRA: &str = "MEG-55";
const ALAKAZAM: &str = "MEG-56";
const RIOLU: &str = "MEG-76";
const MEGA_LUCARIO_EX: &str = "MEG-77";
const FIGHTING: &str = "MEE-14";
const PSYCHIC: &str = "MEE-5";
const ULTRA_BALL: &str = "MEG-131";

/// Three evolution lines (Makuhita → Hariyama, Abra → Kadabra → Alakazam, Riolu → Mega
/// Lucario ex), two Energy types, and filler.
fn deck() -> Contents {
    vec![
        (MAKUHITA.into(), 4),
        (HARIYAMA.into(), 4),
        (ABRA.into(), 4),
        (KADABRA.into(), 4),
        (ALAKAZAM.into(), 4),
        (RIOLU.into(), 4),
        (MEGA_LUCARIO_EX.into(), 4),
        (FIGHTING.into(), 12),
        (PSYCHIC.into(), 12),
        (ULTRA_BALL.into(), 8),
    ]
}

fn strs(prints: &[&str]) -> Vec<String> {
    prints.iter().map(|p| p.to_string()).collect()
}

fn assert_checks(record: &Record) {
    let errors = game::check(record);
    assert!(errors.is_empty(), "{errors:?}");
}

/// A session at your first turn's commands: player 0 wins the coin flip and `first` goes
/// first; your opening hand is `hand`, the first card in it your Active and the rest of
/// its Basics listed in `bench` on the Bench; you draw `draw` for the turn.
fn your_turn_1<'c>(
    cards: &'c Cards,
    hand: &[&str],
    bench: &[usize],
    first: Player,
    draw: &str,
) -> Session<'c> {
    let mut s = Session::new_game(cards, deck(), Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(first)]).unwrap();
    s.call(Outcome::Cards(strs(hand))).unwrap();
    let dealt = s.state().players[0].hand.clone();
    s.submit(Command::PlaceStart {
        active: Some(dealt[0]),
        bench: bench.iter().map(|&i| dealt[i]).collect(),
    })
    .unwrap();
    s.roll().unwrap(); // your prizes
    s.call(Outcome::Cards(strs(&[draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// Ends your turn; the passive opponent takes theirs; you draw `draw` for your next turn.
fn next_turn(s: &mut Session, draw: &str) {
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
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

/// The bottom card of your Active Pokémon.
fn active(s: &Session) -> Id {
    s.state().players[0].active.as_ref().unwrap().stack[0]
}

fn changes(s: &Session, node: usize) -> Vec<ChangeKind> {
    s.record().nodes[node]
        .action
        .changes
        .iter()
        .map(|c| c.kind.clone())
        .collect()
}

const HAND: [&str; 7] = [MAKUHITA, ABRA, HARIYAMA, KADABRA, FIGHTING, FIGHTING, ULTRA_BALL];

#[test]
fn a_stage_1_evolves_the_basic_it_evolves_from_and_keeps_its_energy() {
    let cards = common::cards();
    // Going first: your turn 2 is the first turn either of you can evolve.
    let mut s = your_turn_1(&cards, &HAND, &[], 0, ULTRA_BALL);
    let makuhita = active(&s);
    let fighting = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy {
        card: fighting,
        onto: makuhita,
    })
    .unwrap();
    next_turn(&mut s, ULTRA_BALL);
    let hariyama = in_hand(&s, HARIYAMA)[0];
    let before = s.record().nodes.len();
    s.submit(Command::Evolve {
        card: hariyama,
        onto: makuhita,
    })
    .unwrap();

    assert_eq!(
        s.record().nodes[before].action.kind,
        ActionKind::Evolve {
            player: 0,
            card: hariyama,
            onto: makuhita
        }
    );
    assert_eq!(
        changes(&s, before),
        vec![ChangeKind::Move {
            cards: vec![hariyama],
            to: Loc {
                zone: Zone::Stack { on: makuhita },
                player: None
            }
        }]
    );
    let pk = s.state().players[0].active.as_ref().unwrap();
    assert_eq!(pk.stack, vec![makuhita, hariyama]);
    assert_eq!(pk.attached, vec![fighting]);
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(s.record());
}

#[test]
fn energy_attached_to_an_evolved_pokemon_names_it_by_its_bottom_card() {
    // The record names a Pokémon in play by its bottom card, whichever card of it a command
    // names.
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, &[], 0, ULTRA_BALL);
    let makuhita = active(&s);
    next_turn(&mut s, ULTRA_BALL);
    let hariyama = in_hand(&s, HARIYAMA)[0];
    s.submit(Command::Evolve {
        card: hariyama,
        onto: makuhita,
    })
    .unwrap();
    let fighting = in_hand(&s, FIGHTING)[0];
    let before = s.record().nodes.len();
    s.submit(Command::AttachEnergy {
        card: fighting,
        onto: hariyama,
    })
    .unwrap();

    assert_eq!(
        s.record().nodes[before].action.kind,
        ActionKind::AttachEnergy {
            player: 0,
            card: fighting,
            onto: makuhita
        }
    );
    assert_eq!(
        changes(&s, before),
        vec![ChangeKind::Move {
            cards: vec![fighting],
            to: Loc {
                zone: Zone::Attached { on: makuhita },
                player: None
            }
        }]
    );
    assert_checks(s.record());
}

#[test]
fn no_player_can_evolve_on_their_first_turn() {
    let cards = common::cards();
    for first in [0, 1] {
        // Going first that's global turn 1, going second turn 2.
        let mut s = your_turn_1(&cards, &HAND, &[], first, ULTRA_BALL);
        let hariyama = in_hand(&s, HARIYAMA)[0];
        let makuhita = active(&s);
        let evolve = Command::Evolve {
            card: hariyama,
            onto: makuhita,
        };
        assert_eq!(s.submit(evolve.clone()), Err(Reason::FirstTurn), "first: {first}");
        // Your next turn, it can.
        next_turn(&mut s, ULTRA_BALL);
        s.submit(evolve).unwrap();
    }
}

/// Your Pokémon whose top card is this print, by bottom card.
fn in_play(s: &Session, print: &str) -> Vec<Id> {
    let state = s.state();
    let me = &state.players[0];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| state.print_of(*pk.stack.last().unwrap()) == Some(print))
        .map(|pk| pk.stack[0])
        .collect()
}

#[test]
fn a_pokemon_evolves_only_from_the_one_its_card_names() {
    let cards = common::cards();
    // Makuhita Active, Abra on the Bench.
    let mut s = your_turn_1(&cards, &HAND, &[1], 0, ALAKAZAM);
    next_turn(&mut s, ULTRA_BALL);
    let makuhita = in_play(&s, MAKUHITA)[0];
    let abra = in_play(&s, ABRA)[0];
    let hariyama = in_hand(&s, HARIYAMA)[0];
    let kadabra = in_hand(&s, KADABRA)[0];
    let alakazam = in_hand(&s, ALAKAZAM)[0];
    let ball = in_hand(&s, ULTRA_BALL)[0];
    let evolve = |card, onto| Command::Evolve { card, onto };
    // Hariyama "Evolves from Makuhita", not Abra.
    assert_eq!(s.submit(evolve(hariyama, abra)), Err(Reason::DoesNotEvolveFrom));
    assert_eq!(
        s.submit(evolve(kadabra, makuhita)),
        Err(Reason::DoesNotEvolveFrom)
    );
    // A Stage 2 doesn't go straight onto the Basic (that's Rare Candy's job).
    assert_eq!(s.submit(evolve(alakazam, abra)), Err(Reason::DoesNotEvolveFrom));
    // Nor does a card that isn't an Evolution card.
    assert_eq!(s.submit(evolve(ball, abra)), Err(Reason::DoesNotEvolveFrom));
    s.submit(evolve(kadabra, abra)).unwrap();
    // Kadabra's Psychic Draw asks first: declined.
    s.answer(&[]).unwrap();
    // The next turn, the Stage 2 goes onto the Stage 1.
    next_turn(&mut s, ULTRA_BALL);
    s.submit(evolve(alakazam, abra)).unwrap();
    assert_eq!(s.state().players[0].bench[0].stack, vec![abra, kadabra, alakazam]);
    assert_checks(s.record());
}

#[test]
fn the_turn_a_pokemon_came_into_play_and_last_evolved_are_queries_over_the_history() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, &[], 0, ABRA);
    let makuhita = active(&s);
    // Placed during the setup, turn 0.
    assert_eq!(entered_play_turn(s.state(), makuhita), Some(0));
    assert_eq!(last_evolved_turn(s.state(), makuhita), None);
    let abra = in_hand(&s, ABRA)[0];
    s.submit(Command::PlayBasic { card: abra }).unwrap();
    assert_eq!(entered_play_turn(s.state(), abra), Some(1));
    next_turn(&mut s, ULTRA_BALL);
    let kadabra = in_hand(&s, KADABRA)[0];
    s.submit(Command::Evolve {
        card: kadabra,
        onto: abra,
    })
    .unwrap();
    // Global turn 3, your turn 2. Evolving doesn't change when it came into play; any card of
    // the Pokémon names it.
    assert_eq!(last_evolved_turn(s.state(), abra), Some(3));
    assert_eq!(last_evolved_turn(s.state(), kadabra), Some(3));
    assert_eq!(entered_play_turn(s.state(), kadabra), Some(1));
    // A card that isn't in play has neither.
    let ball = in_hand(&s, ULTRA_BALL)[0];
    assert_eq!(entered_play_turn(s.state(), ball), None);
    assert_eq!(last_evolved_turn(s.state(), ball), None);
}

#[test]
fn a_pokemon_put_into_play_this_turn_cannot_evolve() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, &[], 0, ULTRA_BALL);
    next_turn(&mut s, ULTRA_BALL);
    let abra = in_hand(&s, ABRA)[0];
    s.submit(Command::PlayBasic { card: abra }).unwrap();
    let evolve = Command::Evolve {
        card: in_hand(&s, KADABRA)[0],
        onto: abra,
    };
    assert_eq!(s.submit(evolve.clone()), Err(Reason::PutIntoPlayThisTurn));
    next_turn(&mut s, ULTRA_BALL);
    s.submit(evolve).unwrap();
}

#[test]
fn a_pokemon_cannot_evolve_twice_in_one_turn() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, &[1], 0, ALAKAZAM);
    next_turn(&mut s, ULTRA_BALL);
    let abra = in_play(&s, ABRA)[0];
    s.submit(Command::Evolve {
        card: in_hand(&s, KADABRA)[0],
        onto: abra,
    })
    .unwrap();
    // Kadabra's Psychic Draw asks first: declined.
    s.answer(&[]).unwrap();
    let evolve = Command::Evolve {
        card: in_hand(&s, ALAKAZAM)[0],
        onto: abra,
    };
    assert_eq!(s.submit(evolve.clone()), Err(Reason::EvolvedThisTurn));
    // Naming it by its top card changes nothing.
    let kadabra = *s.state().players[0].bench[0].stack.last().unwrap();
    assert_eq!(
        s.submit(Command::Evolve {
            card: in_hand(&s, ALAKAZAM)[0],
            onto: kadabra
        }),
        Err(Reason::EvolvedThisTurn)
    );
    next_turn(&mut s, ULTRA_BALL);
    s.submit(evolve).unwrap();
}

#[test]
fn legal_commands_offer_each_evolution_card_onto_each_of_your_pokemon() {
    let cards = common::cards();
    let mut s = your_turn_1(&cards, &HAND, &[1], 0, ULTRA_BALL);
    next_turn(&mut s, ULTRA_BALL);
    let (makuhita, abra) = (in_play(&s, MAKUHITA)[0], in_play(&s, ABRA)[0]);
    let (hariyama, kadabra) = (in_hand(&s, HARIYAMA)[0], in_hand(&s, KADABRA)[0]);
    let evolves: Vec<_> = s
        .legal_commands()
        .into_iter()
        .filter(|(c, _)| matches!(c, Command::Evolve { .. }))
        .collect();
    let evolve = |card, onto| Command::Evolve { card, onto };
    assert_eq!(
        evolves,
        vec![
            (evolve(hariyama, makuhita), Ok(())),
            (evolve(hariyama, abra), Err(Reason::DoesNotEvolveFrom)),
            (evolve(kadabra, makuhita), Err(Reason::DoesNotEvolveFrom)),
            (evolve(kadabra, abra), Ok(())),
        ]
    );
}

/// Attaches the first card of this print in your hand to your Active.
fn attach(s: &mut Session, print: &str) -> Id {
    let card = in_hand(s, print)[0];
    let onto = active(s);
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
    card
}

#[test]
fn retreating_discards_the_chosen_energy_and_the_benched_pokemon_becomes_active() {
    let cards = common::cards();
    // Makuhita (Retreat Cost 2) Active with three Energy; Abra on the Bench.
    let hand = [
        MAKUHITA, ABRA, FIGHTING, PSYCHIC, FIGHTING, ULTRA_BALL, ULTRA_BALL,
    ];
    let mut s = your_turn_1(&cards, &hand, &[1], 0, ULTRA_BALL);
    let f1 = attach(&mut s, FIGHTING);
    next_turn(&mut s, ULTRA_BALL);
    let p = attach(&mut s, PSYCHIC);
    next_turn(&mut s, ULTRA_BALL);
    let f2 = attach(&mut s, FIGHTING);
    let makuhita = active(&s);
    let abra = in_play(&s, ABRA)[0];

    s.submit(Command::Retreat { to: abra }).unwrap();
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!(
        choice,
        Choice {
            player: 0,
            kind: ChoiceKind::RetreatCost,
            options: vec![Pick::Card(f1), Pick::Card(p), Pick::Card(f2)],
            min: 2,
            max: 2,
            only: Vec::new(),
        }
    );
    let before = s.record().nodes.len();
    s.answer(&[Pick::Card(p), Pick::Card(f2)]).unwrap();

    assert_eq!(
        s.record().nodes[before].action.kind,
        ActionKind::Retreat {
            player: 0,
            pokemon: makuhita,
            to: abra
        }
    );
    assert_eq!(
        changes(&s, before),
        vec![
            ChangeKind::Move {
                cards: vec![p, f2],
                to: Loc {
                    zone: Zone::Discard,
                    player: None
                }
            },
            ChangeKind::Switch {
                player: 0,
                bench: abra
            },
        ]
    );
    let me = &s.state().players[0];
    assert_eq!(me.active.as_ref().unwrap().stack, vec![abra]);
    assert_eq!(me.bench[0].stack, vec![makuhita]);
    assert_eq!(me.bench[0].attached, vec![f1]);
    assert_eq!(me.discard, vec![p, f2]);
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(s.record());
}

#[test]
fn retreating_without_enough_energy_is_rejected_and_with_just_enough_there_is_no_choice() {
    let cards = common::cards();
    // Abra (Retreat Cost 1) Active, Makuhita on the Bench.
    let hand = [
        ABRA, MAKUHITA, PSYCHIC, ULTRA_BALL, ULTRA_BALL, ULTRA_BALL, ULTRA_BALL,
    ];
    let mut s = your_turn_1(&cards, &hand, &[1], 0, ULTRA_BALL);
    let abra = active(&s);
    let makuhita = in_play(&s, MAKUHITA)[0];
    assert_eq!(
        s.submit(Command::Retreat { to: makuhita }),
        Err(Reason::RetreatCostNotMet)
    );
    let psychic = attach(&mut s, PSYCHIC);
    let before = s.record().nodes.len();
    s.submit(Command::Retreat { to: makuhita }).unwrap();
    // The one Energy is the only way to pay: no choice.
    assert_eq!(
        changes(&s, before),
        vec![
            ChangeKind::Move {
                cards: vec![psychic],
                to: Loc {
                    zone: Zone::Discard,
                    player: None
                }
            },
            ChangeKind::Switch {
                player: 0,
                bench: makuhita
            },
        ]
    );
    assert_eq!(active(&s), makuhita);
    assert_eq!(s.state().players[0].bench[0].stack, vec![abra]);
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(s.record());
}

#[test]
fn a_second_retreat_in_a_turn_is_rejected() {
    let cards = common::cards();
    // Abra Active, Makuhita on the Bench with two Fighting Energy by your turn 3.
    let hand = [
        ABRA, MAKUHITA, PSYCHIC, FIGHTING, FIGHTING, ULTRA_BALL, ULTRA_BALL,
    ];
    let mut s = your_turn_1(&cards, &hand, &[1], 0, ULTRA_BALL);
    let abra = active(&s);
    let makuhita = in_play(&s, MAKUHITA)[0];
    for turn in 0..2 {
        if turn > 0 {
            next_turn(&mut s, ULTRA_BALL);
        }
        let fighting = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card: fighting,
            onto: makuhita,
        })
        .unwrap();
    }
    next_turn(&mut s, ULTRA_BALL);
    attach(&mut s, PSYCHIC);
    assert!(!retreated_this_turn(s.state(), 0));
    s.submit(Command::Retreat { to: makuhita }).unwrap();
    assert!(retreated_this_turn(s.state(), 0));
    // Makuhita has the Energy for its Retreat Cost of 2, but you've retreated this turn.
    assert_eq!(
        s.submit(Command::Retreat { to: abra }),
        Err(Reason::AlreadyRetreated)
    );
    // Next turn you may retreat again.
    next_turn(&mut s, ULTRA_BALL);
    assert!(!retreated_this_turn(s.state(), 0));
    s.submit(Command::Retreat { to: abra }).unwrap();
    assert_eq!(active(&s), abra);
    assert_checks(s.record());
}

#[test]
fn retreat_is_offered_once_per_benched_pokemon_and_not_at_all_with_an_empty_bench() {
    let cards = common::cards();
    let hand = [ABRA, MAKUHITA, RIOLU, PSYCHIC, ULTRA_BALL, ULTRA_BALL, ULTRA_BALL];
    let retreats = |s: &Session| -> Vec<_> {
        s.legal_commands()
            .into_iter()
            .filter(|(c, _)| matches!(c, Command::Retreat { .. }))
            .collect()
    };
    let s = your_turn_1(&cards, &hand, &[], 0, ULTRA_BALL);
    assert_eq!(retreats(&s), vec![]);
    let mut s = your_turn_1(&cards, &hand, &[1, 2], 0, ULTRA_BALL);
    let (makuhita, riolu) = (in_play(&s, MAKUHITA)[0], in_play(&s, RIOLU)[0]);
    assert_eq!(
        retreats(&s),
        vec![
            (Command::Retreat { to: makuhita }, Err(Reason::RetreatCostNotMet)),
            (Command::Retreat { to: riolu }, Err(Reason::RetreatCostNotMet)),
        ]
    );
    attach(&mut s, PSYCHIC);
    assert_eq!(
        retreats(&s),
        vec![
            (Command::Retreat { to: makuhita }, Ok(())),
            (Command::Retreat { to: riolu }, Ok(())),
        ]
    );
}

/// The session's record with `pokemon` made Poisoned and Confused in its last node (a stand-in
/// for attacks that did it; `engine_conditions.rs` gives them by real attacks), reopened there.
fn with_conditions<'c>(cards: &'c Cards, s: &Session, pokemon: Id) -> Session<'c> {
    let mut record = s.record().clone();
    let last = record.nodes.len() - 1;
    for add in [ConditionKind::Poisoned, ConditionKind::Confused] {
        std::sync::Arc::make_mut(&mut record.nodes[last].action)
            .changes
            .push(Change {
                kind: ChangeKind::Condition {
                    pokemon,
                    add: Some(add),
                    remove: None,
                },
                note: Note::default(),
            });
    }
    let s = Session::at(cards, record, Some(last), Some(1), 1).unwrap();
    let conditions = &s.state().players[0].active.as_ref().unwrap().conditions;
    assert!(conditions.poisoned && conditions.rotation.is_some());
    s
}

#[test]
fn evolving_and_retreating_clear_special_conditions() {
    let cards = common::cards();
    let hand = [
        MAKUHITA, ABRA, HARIYAMA, FIGHTING, FIGHTING, ULTRA_BALL, ULTRA_BALL,
    ];
    let mut s = your_turn_1(&cards, &hand, &[1], 0, ULTRA_BALL);
    attach(&mut s, FIGHTING);
    next_turn(&mut s, ULTRA_BALL);
    attach(&mut s, FIGHTING);
    let makuhita = active(&s);
    let abra = in_play(&s, ABRA)[0];

    // "When a Pokémon evolves, it recovers from all Special Conditions."
    let mut evolved = with_conditions(&cards, &s, makuhita);
    let hariyama = in_hand(&evolved, HARIYAMA)[0];
    evolved
        .submit(Command::Evolve {
            card: hariyama,
            onto: makuhita,
        })
        .unwrap();
    let pk = evolved.state().players[0].active.as_ref().unwrap();
    assert_eq!(pk.conditions, Default::default());
    assert_checks(evolved.record());

    // "... or moves to the Bench": Makuhita retreats.
    let mut retreated = with_conditions(&cards, &s, makuhita);
    retreated.submit(Command::Retreat { to: abra }).unwrap();
    let me = &retreated.state().players[0];
    assert_eq!(me.bench[0].stack, vec![makuhita]);
    assert_eq!(me.bench[0].conditions, Default::default());
    assert_checks(retreated.record());
}
