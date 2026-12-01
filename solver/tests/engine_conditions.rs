//! Special Conditions from attacks (ticket M4 13) and Pokémon Checkup (M4 14), through the
//! engine's seam. The conditions come from real attacks (the card files of Exeggcute,
//! Zeraora, Mr. Mime and Gligar) against an opponent with a known deck, who goes first, or
//! are written into the record by hand where no single attack gives them.

mod common;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Chance, ChanceKind};
use porytools_solver::engine::{Command, Opponent, Outcome, Pause, Pick, Reason, Session};
use porytools_solver::game::action::{ActionKind, Change, ChangeKind, Coin, ConditionKind, Note};
use porytools_solver::game::queries::paralysis_ends;
use porytools_solver::game::state::Conditions;
use porytools_solver::game::{self, Id, Player};

/// Hypnosis {C}: "Your opponent's Active Pokémon is now Asleep."
const EXEGGCUTE: &str = "30C-1";
/// Shocking Knuckle {C}, 20: "Flip a coin. If heads, your opponent's Active Pokémon is now
/// Paralyzed."
const ZERAORA: &str = "TEF-57";
/// Eerie Wave {P}, 20 (its second attack): "Your opponent's Active Pokémon is now Confused."
/// Resistance Fighting.
const MR_MIME: &str = "TEF-63";
/// Fighting; Poison Jab {F}, 10: "Your opponent's Active Pokémon is now Poisoned."
const GLIGAR: &str = "PFL-49";
/// Retreat Cost 2; Corkscrew Punch {F}, 10.
const MAKUHITA: &str = "MEG-72";
/// Stage 1, evolves from Makuhita.
const HARIYAMA: &str = "MEG-73";
const ABRA: &str = "MEG-54";
const LIGHTNING: &str = "MEE-4";
const FIGHTING: &str = "MEE-6";
const PSYCHIC: &str = "MEE-5";

fn strs(prints: &[&str]) -> Vec<String> {
    prints.iter().map(|p| p.to_string()).collect()
}

fn active(s: &Session, player: Player) -> Id {
    s.state().players[player as usize].active.as_ref().unwrap().stack[0]
}

fn conditions(s: &Session, player: Player) -> Conditions {
    s.state().players[player as usize]
        .active
        .as_ref()
        .unwrap()
        .conditions
}

fn attach(s: &mut Session, player: Player, print: &str) {
    let card = *s.state().players[player as usize]
        .hand
        .iter()
        .find(|&&id| s.state().print_of(id) == Some(print))
        .unwrap();
    let onto = active(s, player);
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
}

fn assert_checks(s: &Session) {
    let errors = game::check(s.record());
    assert!(errors.is_empty(), "{errors:?}");
}

/// A game where the opponent (player 1) goes first, with these opening hands (each first card
/// Active, the opponent's second Benched), at your turn 1's commands (global turn 2) after the
/// opponent attached `their_energy` to their Active on their turn 1.
fn your_turn_1<'c>(
    cards: &'c Cards,
    yours: (&[(&str, u32)], [&str; 7]),
    theirs: (&[(&str, u32)], [&str; 7], usize),
    your_energy: &str,
    their_energy: &str,
) -> Session<'c> {
    let list = |l: &[(&str, u32)]| l.iter().map(|(p, n)| (p.to_string(), *n)).collect::<Vec<_>>();
    let mut s = Session::new_game(cards, list(yours.0), Opponent::Deck(list(theirs.0)), 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(1)]).unwrap();
    s.call(Outcome::Cards(strs(&yours.1))).unwrap();
    s.call(Outcome::Cards(strs(&theirs.1))).unwrap();
    for (player, bench) in [(0, 0), (1, theirs.2)] {
        let hand = s.state().players[player].hand.clone();
        s.submit(Command::PlaceStart {
            active: Some(hand[0]),
            bench: hand[1..=bench].to_vec(),
        })
        .unwrap();
    }
    s.call(Outcome::Cards(strs(&[your_energy; 6]))).unwrap();
    s.call(Outcome::Cards(strs(&[their_energy; 6]))).unwrap();
    s.call(Outcome::Cards(strs(&[their_energy]))).unwrap();
    attach(&mut s, 1, their_energy);
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[your_energy]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// Makuhita Active with Abra on the Bench and Hariyama in hand.
const MAKUHITA_DECK: [(&str, u32); 4] = [(MAKUHITA, 4), (HARIYAMA, 4), (ABRA, 4), (FIGHTING, 48)];
const MAKUHITA_HAND: [&str; 7] = [MAKUHITA, ABRA, HARIYAMA, FIGHTING, FIGHTING, FIGHTING, FIGHTING];

/// Your `attacker` uses its attack at `position` on Makuhita (coin flips called `coins`: the
/// attack's, then Checkup's), and
/// the opponent is at their turn 2's commands with a second Fighting Energy on Makuhita, so
/// it could pay its Retreat Cost and Corkscrew Punch.
fn makuhita_after<'c>(cards: &'c Cards, attacker: &str, position: u8, coins: &[Coin]) -> Session<'c> {
    let yours = [(attacker, 4), (LIGHTNING, 28), (PSYCHIC, 28)];
    let energy = if attacker == MR_MIME { PSYCHIC } else { LIGHTNING };
    let hand = [attacker, energy, energy, energy, energy, energy, energy];
    let mut s = your_turn_1(
        cards,
        (&yours, hand),
        (&MAKUHITA_DECK, MAKUHITA_HAND, 1),
        energy,
        FIGHTING,
    );
    attach(&mut s, 0, energy);
    s.submit(Command::Attack { attack: position }).unwrap();
    for &coin in coins {
        s.call(Outcome::Coin(coin)).unwrap();
    }
    s.call(Outcome::Cards(strs(&[FIGHTING]))).unwrap();
    attach(&mut s, 1, FIGHTING);
    assert_eq!(s.pause(), &Pause::Commands(1));
    s
}

fn verdict(s: &Session, command: &Command) -> Option<Result<(), Reason>> {
    s.legal_commands()
        .into_iter()
        .find(|(c, _)| c == command)
        .map(|(_, verdict)| verdict)
}

fn abra(s: &Session) -> Id {
    s.state().players[1].bench[0].stack[0]
}

fn assert_cannot_attack_or_retreat(s: &mut Session, reason: Reason) {
    let attack = Command::Attack { attack: 0 };
    let retreat = Command::Retreat { to: abra(s) };
    let nodes = s.record().nodes.len();
    assert_eq!(verdict(s, &attack), Some(Err(reason)));
    assert_eq!(verdict(s, &retreat), Some(Err(reason)));
    assert_eq!(s.submit(attack), Err(reason));
    assert_eq!(s.submit(retreat), Err(reason));
    assert_eq!(s.record().nodes.len(), nodes);
}

#[test]
fn an_asleep_active_cannot_attack_or_retreat() {
    let cards = common::cards();
    let mut s = makuhita_after(&cards, EXEGGCUTE, 0, &[Coin::Tails]);
    assert_eq!(conditions(&s, 1).rotation, Some(ConditionKind::Asleep));
    assert_cannot_attack_or_retreat(&mut s, Reason::Asleep);
}

#[test]
fn a_paralyzed_active_cannot_attack_or_retreat() {
    let cards = common::cards();
    let mut s = makuhita_after(&cards, ZERAORA, 0, &[Coin::Heads]);
    assert_eq!(conditions(&s, 1).rotation, Some(ConditionKind::Paralyzed));
    assert_cannot_attack_or_retreat(&mut s, Reason::Paralyzed);
}

#[test]
fn after_shocking_knuckles_tails_the_active_can_attack_and_retreat() {
    let cards = common::cards();
    let s = makuhita_after(&cards, ZERAORA, 0, &[Coin::Tails]);
    assert_eq!(conditions(&s, 1), Conditions::default());
    assert_eq!(verdict(&s, &Command::Attack { attack: 0 }), Some(Ok(())));
    assert_eq!(verdict(&s, &Command::Retreat { to: abra(&s) }), Some(Ok(())));
}

#[test]
fn a_confused_active_can_retreat_and_retreating_clears_its_conditions() {
    let cards = common::cards();
    let mut s = makuhita_after(&cards, MR_MIME, 1, &[]);
    let makuhita = active(&s, 1);
    assert_eq!(conditions(&s, 1).rotation, Some(ConditionKind::Confused));
    let abra = abra(&s);
    s.submit(Command::Retreat { to: abra }).unwrap();
    let them = &s.state().players[1];
    assert_eq!(them.bench[0].stack, vec![makuhita]);
    assert_eq!(them.bench[0].conditions, Conditions::default());
    assert_checks(&s);
}

#[test]
fn an_asleep_active_can_evolve_and_evolving_clears_its_conditions() {
    let cards = common::cards();
    let mut s = makuhita_after(&cards, EXEGGCUTE, 0, &[Coin::Tails]);
    let makuhita = active(&s, 1);
    let hariyama = *s.state().players[1]
        .hand
        .iter()
        .find(|&&id| s.state().print_of(id) == Some(HARIYAMA))
        .unwrap();
    s.submit(Command::Evolve {
        card: hariyama,
        onto: makuhita,
    })
    .unwrap();
    assert_eq!(conditions(&s, 1), Conditions::default());
    assert_checks(&s);
}

/// Your Gligar, Confused by the opponent's Mr. Mime's Eerie Wave on their turn 2, at your
/// turn 2's commands with a Fighting Energy attached.
fn confused_gligar(cards: &Cards) -> Session<'_> {
    let yours = [(GLIGAR, 4), (FIGHTING, 56)];
    let hand = [GLIGAR, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let theirs = [(MR_MIME, 4), (PSYCHIC, 56)];
    let their_hand = [MR_MIME, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1(cards, (&yours, hand), (&theirs, their_hand, 0), FIGHTING, PSYCHIC);
    attach(&mut s, 0, FIGHTING);
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[PSYCHIC]))).unwrap();
    s.submit(Command::Attack { attack: 1 }).unwrap();
    s.call(Outcome::Cards(strs(&[FIGHTING]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(conditions(&s, 0).rotation, Some(ConditionKind::Confused));
    s
}

fn changes(s: &Session, node: usize) -> Vec<ChangeKind> {
    s.record().nodes[node]
        .action
        .changes
        .iter()
        .map(|c| c.kind.clone())
        .collect()
}

#[test]
fn a_confused_attack_on_a_called_tails_puts_3_damage_counters_on_the_attacker_and_does_nothing_else() {
    let cards = common::cards();
    let mut s = confused_gligar(&cards);
    let gligar = active(&s, 0);
    let counters = s.state().players[0].active.as_ref().unwrap().counters;
    let at = s.record().nodes.len();

    s.submit(Command::Attack { attack: 0 }).unwrap();
    assert!(matches!(s.pause(), Pause::Chance(_)), "{:?}", s.pause());
    s.call(Outcome::Coin(Coin::Tails)).unwrap();

    let node = &s.record().nodes[at];
    assert!(node.called);
    assert!(matches!(node.action.kind, ActionKind::Attack { player: 0, .. }));
    assert_eq!(
        changes(&s, at),
        [
            ChangeKind::CoinFlip { result: Coin::Tails },
            ChangeKind::Counters {
                pokemon: gligar,
                count: 3
            },
        ]
    );
    // Attacking still ends the turn.
    assert_eq!(
        s.record().nodes[at + 1].action.kind,
        ActionKind::EndTurn { player: 0 }
    );
    assert_eq!(conditions(&s, 1), Conditions::default());
    let me = &s.state().players[0];
    assert_eq!(me.active.as_ref().unwrap().counters, counters + 3);
    assert_checks(&s);
}

#[test]
fn a_confused_attack_on_heads_goes_ahead() {
    let cards = common::cards();
    let mut s = confused_gligar(&cards);
    let mr_mime = active(&s, 1);
    let at = s.record().nodes.len();

    s.submit(Command::Attack { attack: 0 }).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();

    // Poison Jab's 10 is 0 after Mr. Mime's Fighting Resistance: no damage change.
    assert_eq!(
        changes(&s, at),
        [
            ChangeKind::CoinFlip { result: Coin::Heads },
            ChangeKind::Condition {
                pokemon: mr_mime,
                add: Some(ConditionKind::Poisoned),
                remove: None
            },
        ]
    );
    assert_checks(&s);
}

/// The session's record with these Special Conditions added to your Active in its last node
/// (a stand-in for earlier attacks that did it), reopened there.
fn with_conditions<'c>(cards: &'c Cards, s: &Session, conditions: &[ConditionKind]) -> Session<'c> {
    let yours: Vec<_> = conditions.iter().map(|&c| (0, c)).collect();
    with_conditions_on(cards, s, &yours)
}

/// As `with_conditions`, for each (player, condition) on that player's Active.
fn with_conditions_on<'c>(
    cards: &'c Cards,
    s: &Session,
    conditions: &[(Player, ConditionKind)],
) -> Session<'c> {
    let mut record = s.record().clone();
    let last = record.nodes.len() - 1;
    for &(player, add) in conditions {
        let pokemon = active(s, player);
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
    Session::at(cards, record, Some(last), None, 1).unwrap()
}

/// Your Makuhita against the opponent's Makuhita, at your turn 1's commands with your Active
/// given `conditions`.
fn makuhita_with<'c>(cards: &'c Cards, conditions: &[ConditionKind]) -> Session<'c> {
    let s = your_turn_1(
        cards,
        (&MAKUHITA_DECK, MAKUHITA_HAND),
        (&MAKUHITA_DECK, MAKUHITA_HAND, 1),
        FIGHTING,
        FIGHTING,
    );
    let s = with_conditions(cards, &s, conditions);
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

fn coin_flip() -> Pause {
    Pause::Chance(Chance {
        kind: ChanceKind::CoinFlip,
        pool: Vec::new(),
        unknown: None,
    })
}

fn removed(pokemon: Id, condition: ConditionKind) -> ChangeKind {
    ChangeKind::Condition {
        pokemon,
        add: None,
        remove: Some(condition),
    }
}

#[test]
fn checkup_puts_1_damage_counter_for_poisoned_then_2_for_burned_then_flips_for_burned() {
    let cards = common::cards();
    let mut s = makuhita_with(&cards, &[ConditionKind::Poisoned, ConditionKind::Burned]);
    let makuhita = active(&s, 0);
    let at = s.record().nodes.len();

    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.pause(), &coin_flip());
    s.call(Outcome::Coin(Coin::Heads)).unwrap();

    assert_eq!(
        s.record().nodes[at].action.kind,
        ActionKind::EndTurn { player: 0 }
    );
    let checkup = &s.record().nodes[at + 1];
    assert_eq!(checkup.action.kind, ActionKind::Checkup);
    assert!(checkup.called);
    // Heads: it recovers from Burned.
    assert_eq!(
        changes(&s, at + 1),
        [
            ChangeKind::Counters {
                pokemon: makuhita,
                count: 1
            },
            ChangeKind::Counters {
                pokemon: makuhita,
                count: 2
            },
            ChangeKind::CoinFlip { result: Coin::Heads },
            removed(makuhita, ConditionKind::Burned),
        ]
    );
    let me = &s.state().players[0];
    assert_eq!(me.active.as_ref().unwrap().counters, 3);
    assert_eq!(
        conditions(&s, 0),
        Conditions {
            rotation: None,
            poisoned: true,
            burned: false
        }
    );
    // Then the opponent's turn starts with their draw.
    assert_eq!(s.record().nodes.len(), at + 2);
    assert!(
        matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 1, count: 1 },
                ..
            })
        ),
        "{:?}",
        s.pause()
    );
    assert_checks(&s);
}

#[test]
fn with_both_players_conditioned_the_player_whose_turn_just_ended_goes_first_within_each_condition() {
    // Owner, 2026-11-29.
    let cards = common::cards();
    let s = your_turn_1(
        &cards,
        (&MAKUHITA_DECK, MAKUHITA_HAND),
        (&MAKUHITA_DECK, MAKUHITA_HAND, 1),
        FIGHTING,
        FIGHTING,
    );
    let both = [
        (0, ConditionKind::Poisoned),
        (0, ConditionKind::Burned),
        (1, ConditionKind::Poisoned),
        (1, ConditionKind::Burned),
    ];
    let mut s = with_conditions_on(&cards, &s, &both);
    let (yours, theirs) = (active(&s, 0), active(&s, 1));
    let at = s.record().nodes.len();

    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.call(Outcome::Coin(Coin::Tails)).unwrap();

    let counters = |pokemon, count| ChangeKind::Counters { pokemon, count };
    assert_eq!(s.record().nodes[at + 1].action.kind, ActionKind::Checkup);
    assert_eq!(
        changes(&s, at + 1),
        [
            counters(yours, 1),
            counters(theirs, 1),
            counters(yours, 2),
            ChangeKind::CoinFlip { result: Coin::Heads },
            removed(yours, ConditionKind::Burned),
            counters(theirs, 2),
            ChangeKind::CoinFlip { result: Coin::Tails },
        ]
    );
    assert_checks(&s);
}

#[test]
fn a_pokemon_paralyzed_on_its_owners_turn_recovers_at_the_checkup_after_their_next_turn() {
    // Owner, 2026-11-29: it isn't Paralyzed "since the beginning of your last turn" at the
    // Checkup right after the turn it was Paralyzed.
    let cards = common::cards();
    let mut s = makuhita_with(&cards, &[ConditionKind::Paralyzed]);
    let makuhita = active(&s, 0);

    // Your turn 1 ends: it stays Paralyzed through the opponent's turn.
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[FIGHTING]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(1));
    assert_eq!(conditions(&s, 0).rotation, Some(ConditionKind::Paralyzed));

    // And through your turn 2.
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(strs(&[FIGHTING]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(conditions(&s, 0).rotation, Some(ConditionKind::Paralyzed));
    assert_eq!(
        verdict(&s, &Command::Attack { attack: 0 }),
        Some(Err(Reason::Paralyzed))
    );
    assert!(
        !s.record()
            .nodes
            .iter()
            .any(|n| n.action.kind == ActionKind::Checkup)
    );

    // It recovers at the Checkup after your turn 2.
    let at = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.record().nodes[at + 1].action.kind, ActionKind::Checkup);
    assert_eq!(changes(&s, at + 1), [removed(makuhita, ConditionKind::Paralyzed)]);
    assert_eq!(conditions(&s, 0), Conditions::default());
    assert_checks(&s);
}

/// The record's last `checkup` node.
fn last_checkup(s: &Session) -> usize {
    s.record()
        .nodes
        .iter()
        .rposition(|n| n.action.kind == ActionKind::Checkup)
        .expect("a checkup")
}

#[test]
fn an_asleep_pokemon_wakes_up_on_a_called_heads_at_checkup() {
    let cards = common::cards();
    let s = makuhita_after(&cards, EXEGGCUTE, 0, &[Coin::Heads]);
    let makuhita = active(&s, 1);
    let at = last_checkup(&s);
    assert_eq!(
        s.record().nodes[at - 1].action.kind,
        ActionKind::EndTurn { player: 0 }
    );
    assert!(s.record().nodes[at].called);
    assert_eq!(
        changes(&s, at),
        [
            ChangeKind::CoinFlip { result: Coin::Heads },
            removed(makuhita, ConditionKind::Asleep),
        ]
    );
    assert_eq!(conditions(&s, 1), Conditions::default());
    assert_eq!(verdict(&s, &Command::Attack { attack: 0 }), Some(Ok(())));
    assert_checks(&s);
}

#[test]
fn an_asleep_pokemon_stays_asleep_on_tails_at_checkup() {
    let cards = common::cards();
    let s = makuhita_after(&cards, EXEGGCUTE, 0, &[Coin::Tails]);
    let at = last_checkup(&s);
    assert_eq!(changes(&s, at), [ChangeKind::CoinFlip { result: Coin::Tails }]);
    assert_eq!(conditions(&s, 1).rotation, Some(ConditionKind::Asleep));
    assert_checks(&s);
}

#[test]
fn paralysis_from_your_turn_ends_after_the_opponents_next_turn() {
    let cards = common::cards();
    // Your turn 1 is global turn 2; the opponent's next turn is global turn 3.
    let mut s = makuhita_after(&cards, ZERAORA, 0, &[Coin::Heads]);
    let makuhita = active(&s, 1);
    assert_eq!(s.state().turn, 3);
    assert_eq!(paralysis_ends(s.state(), makuhita), Some(3));
    // The Checkup after your turn left it Paralyzed (and so wrote nothing).
    assert!(
        !s.record()
            .nodes
            .iter()
            .any(|n| n.action.kind == ActionKind::Checkup)
    );
    assert_eq!(conditions(&s, 1).rotation, Some(ConditionKind::Paralyzed));

    let at = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(s.record().nodes[at + 1].action.kind, ActionKind::Checkup);
    assert_eq!(changes(&s, at + 1), [removed(makuhita, ConditionKind::Paralyzed)]);
    assert_eq!(conditions(&s, 1), Conditions::default());
    assert_checks(&s);
}

const FUECOCO: &str = "SSP-29";
const FIRE: &str = "MEE-2";

/// The conditions Sample for the replay page: Gligar's Poison Jab against Fuecoco's Heat
/// Burn, both decks known, played by the scripted driver with a fixed seed (every flip
/// rolled) until a Checkup has both Poisoned's and Burned's damage counters and a Burned
/// Pokémon has recovered on heads. Written into the
/// fixtures by `cargo test`; CI checks it's current.
#[test]
fn writes_the_conditions_sample() {
    let cards = common::cards();
    let list = |l: [(&str, u32); 2]| l.iter().map(|(p, n)| (p.to_string(), *n)).collect::<Vec<_>>();
    let mut s = Session::new_game(
        &cards,
        list([(GLIGAR, 4), (FIGHTING, 56)]),
        Opponent::Deck(list([(FUECOCO, 4), (FIRE, 56)])),
        1,
    );
    // A Checkup where both players' Actives take damage counters (one Poisoned, one Burned),
    // and one where Burned ends.
    let both = |s: &Session| {
        let checkups = || {
            s.record()
                .nodes
                .iter()
                .filter(|n| n.action.kind == ActionKind::Checkup)
        };
        let recovered = checkups().any(|n| {
            n.action.changes.iter().any(|c| {
                matches!(
                    c.kind,
                    ChangeKind::Condition {
                        remove: Some(ConditionKind::Burned),
                        ..
                    }
                )
            })
        });
        recovered
            && s.record().nodes.iter().any(|n| {
                n.action.kind == ActionKind::Checkup
                    && [1, 2].iter().all(|&k| {
                        n.action
                            .changes
                            .iter()
                            .any(|c| matches!(c.kind, ChangeKind::Counters { count, .. } if count == k))
                    })
            })
    };
    common::engine::drive_until(&mut s, both);
    assert!(both(&s), "{:?}", s.pause());
    assert_checks(&s);
    for player in [0, 1] {
        let errors = game::check(&game::project(s.record(), player).unwrap());
        assert!(errors.is_empty(), "{errors:?}");
    }
    let json = serde_json::to_string_pretty(
        &serde_json::from_str::<serde_json::Value>(&s.record().to_json()).unwrap(),
    )
    .unwrap()
        + "\n";
    let path = format!(
        "{}/tests/fixtures/engine-conditions.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
        std::fs::write(&path, json).unwrap();
    }
}
