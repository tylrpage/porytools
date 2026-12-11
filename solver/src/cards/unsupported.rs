//! Cards without an effect, played as blank (`docs/engine.md`, "Unsupported cards"): each
//! kind's behaviour, through the engine.

use crate::cards::testing::{assert_checks, in_hand, last_changes, your_turn_1, your_turn_1_going_second};
use crate::cards::{Status, status, testing};
use crate::engine::{Command, Reason, Session};
use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

const MAKUHITA: &str = "MEG-72";
const FIGHTING: &str = "MEE-6";
/// Team Rocket's Petrel (ASC-207): "Search your deck for a Trainer card, reveal it, and put
/// it into your hand. Then, shuffle your deck."
const PETREL: &str = "ASC-207";
/// Cook (TWM-147): "Heal 70 damage from your Active Pokémon."
const COOK: &str = "TWM-147";

fn at(zone: Zone) -> Loc {
    Loc { zone, player: None }
}

fn offered(s: &Session, command: &Command) -> Option<Result<(), Reason>> {
    s.legal_commands()
        .into_iter()
        .find(|(c, _)| c == command)
        .map(|(_, verdict)| verdict)
}

fn unsupported(print: &str) {
    let card = testing::cards().of_print(print).unwrap();
    assert_eq!(status(card), Status::Unsupported, "{}", card.name);
}

fn deck(extra: &[(&str, u32)]) -> Vec<(String, u32)> {
    let mut deck = vec![(MAKUHITA.to_string(), 4)];
    let others: u32 = extra.iter().map(|(_, n)| n).sum();
    deck.extend(extra.iter().map(|(p, n)| (p.to_string(), *n)));
    deck.push((FIGHTING.to_string(), 56 - others));
    deck
}

#[test]
fn an_unsupported_supporter_plays_goes_to_the_discard_and_blocks_a_second() {
    unsupported(PETREL);
    unsupported(COOK);
    let hand = [MAKUHITA, PETREL, COOK, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(
        deck(&[(PETREL, 4), (COOK, 4)]),
        &hand,
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let petrel = in_hand(&s, PETREL)[0];
    let cook = in_hand(&s, COOK)[0];
    let hand_before = s.state().players[0].hand.len();
    assert_eq!(offered(&s, &Command::PlayCard { card: petrel }), Some(Ok(())));
    s.submit(Command::PlayCard { card: petrel }).unwrap();
    let node = s.record().nodes.last().unwrap();
    assert_eq!(
        node.action.kind,
        ActionKind::PlayCard {
            player: 0,
            card: petrel
        }
    );
    // Blank: it goes through pending to the discard pile, and nothing else happens.
    assert_eq!(
        last_changes(&s),
        [
            ChangeKind::Move {
                cards: vec![petrel],
                to: at(Zone::Pending),
            },
            ChangeKind::Move {
                cards: vec![petrel],
                to: at(Zone::Discard),
            },
        ]
    );
    assert_eq!(s.state().players[0].discard, [petrel]);
    assert_eq!(s.state().players[0].hand.len(), hand_before - 1);
    // It still counts as the turn's Supporter.
    assert_eq!(
        offered(&s, &Command::PlayCard { card: cook }),
        Some(Err(Reason::SupporterAlreadyPlayed))
    );
    assert_checks(&s);
}

#[test]
fn an_unsupported_supporter_cannot_be_played_going_first_on_turn_1() {
    let hand = [MAKUHITA, PETREL, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1(deck(&[(PETREL, 4)]), &hand, 0, &[FIGHTING; 6], FIGHTING);
    let petrel = in_hand(&s, PETREL)[0];
    assert_eq!(
        offered(&s, &Command::PlayCard { card: petrel }),
        Some(Err(Reason::FirstTurnGoingFirst))
    );
}

/// Gravity Mountain (SSP-177): "Each Stage 2 Pokémon in play (both yours and your
/// opponent's) gets -30 HP."
const GRAVITY_MOUNTAIN: &str = "SSP-177";
/// Community Center (TWM-146): "Once during each player's turn, if they played a Supporter
/// card from their hand this turn, they may heal 10 damage from each of their Pokémon."
const COMMUNITY_CENTER: &str = "TWM-146";

#[test]
fn an_unsupported_stadium_is_played_into_the_stadium_spot_once_a_turn() {
    unsupported(GRAVITY_MOUNTAIN);
    unsupported(COMMUNITY_CENTER);
    let hand = [
        MAKUHITA,
        GRAVITY_MOUNTAIN,
        GRAVITY_MOUNTAIN,
        COMMUNITY_CENTER,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let deck = deck(&[(GRAVITY_MOUNTAIN, 4), (COMMUNITY_CENTER, 4)]);
    // Going first: a Stadium, unlike a Supporter, can be played on turn 1.
    let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let mountains = in_hand(&s, GRAVITY_MOUNTAIN);
    let center = in_hand(&s, COMMUNITY_CENTER)[0];
    s.submit(Command::PlayCard { card: mountains[0] }).unwrap();
    assert_eq!(
        last_changes(&s),
        [ChangeKind::Move {
            cards: vec![mountains[0]],
            to: at(Zone::Stadium),
        }]
    );
    assert_eq!(s.state().stadium, [mountains[0]]);
    // "You may play only 1 Stadium card during your turn."
    assert_eq!(
        offered(&s, &Command::PlayCard { card: center }),
        Some(Err(Reason::StadiumAlreadyPlayed))
    );
    testing::next_turn(&mut s, FIGHTING);
    // A Stadium with the same name as the one in play can't be played.
    assert_eq!(
        offered(&s, &Command::PlayCard { card: mountains[1] }),
        Some(Err(Reason::SameStadiumInPlay))
    );
    // Another one replaces it: the old Stadium goes to its owner's discard pile.
    s.submit(Command::PlayCard { card: center }).unwrap();
    assert_eq!(
        last_changes(&s),
        [
            ChangeKind::Move {
                cards: vec![center],
                to: at(Zone::Stadium),
            },
            ChangeKind::Move {
                cards: vec![mountains[0]],
                to: at(Zone::Discard),
            },
        ]
    );
    assert_eq!(s.state().stadium, [center]);
    assert_eq!(s.state().players[0].discard, [mountains[0]]);
    assert_checks(&s);
}

/// Heavy Baton (TEF-151): "If the Pokémon this card is attached to has a Retreat Cost of
/// exactly 4, is in the Active Spot, and is Knocked Out by damage from an attack from your
/// opponent's Pokémon, move up to 3 Basic Energy cards from that Pokémon to your Benched
/// Pokémon in any way you like."
const HEAVY_BATON: &str = "TEF-151";

#[test]
fn an_unsupported_tool_is_attached_to_a_pokemon_without_one() {
    use crate::engine::{Choice, ChoiceKind, Pause, Pick};
    unsupported(HEAVY_BATON);
    let hand = [
        MAKUHITA,
        MAKUHITA,
        HEAVY_BATON,
        HEAVY_BATON,
        HEAVY_BATON,
        FIGHTING,
        FIGHTING,
    ];
    let mut s = your_turn_1(deck(&[(HEAVY_BATON, 4)]), &hand, 1, &[FIGHTING; 6], FIGHTING);
    let active = s.state().players[0].active.as_ref().unwrap().stack[0];
    let benched = s.state().players[0].bench[0].stack[0];
    let batons = in_hand(&s, HEAVY_BATON);
    s.submit(Command::PlayCard { card: batons[0] }).unwrap();
    // Which of your Pokémon gets it.
    assert_eq!(
        s.pause(),
        &Pause::Choice(Choice {
            player: 0,
            kind: ChoiceKind::InPlay,
            options: vec![Pick::Card(active), Pick::Card(benched)],
            min: 1,
            max: 1,
            only: Vec::new(),
        })
    );
    s.answer(&[Pick::Card(benched)]).unwrap();
    let node = s.record().nodes.last().unwrap();
    assert_eq!(
        node.action.kind,
        ActionKind::PlayCard {
            player: 0,
            card: batons[0]
        }
    );
    assert_eq!(
        last_changes(&s),
        [ChangeKind::Move {
            cards: vec![batons[0]],
            to: at(Zone::Attached { on: benched }),
        }]
    );
    assert_eq!(s.state().players[0].bench[0].attached, [batons[0]]);
    // One Tool per Pokémon: only the Active can take the next, so no choice.
    s.submit(Command::PlayCard { card: batons[1] }).unwrap();
    assert_eq!(
        last_changes(&s),
        [ChangeKind::Move {
            cards: vec![batons[1]],
            to: at(Zone::Attached { on: active }),
        }]
    );
    assert_eq!(
        offered(&s, &Command::PlayCard { card: batons[2] }),
        Some(Err(Reason::NoRoomForTool))
    );
    assert_checks(&s);
}

/// Jet Energy (PAL-190): "As long as this card is attached to a Pokémon, it provides
/// Colorless Energy. When you attach this card from your hand to 1 of your Benched Pokémon,
/// switch that Pokémon with your Active Pokémon."
const JET_ENERGY: &str = "PAL-190";
/// Lechonk (SCR-126): Rear Kick {C} 30, no text.
const LECHONK: &str = "SCR-126";

#[test]
fn an_unsupported_special_energy_uses_the_attachment_and_pays_no_cost() {
    unsupported(JET_ENERGY);
    let hand = [
        LECHONK, JET_ENERGY, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let deck = vec![
        (LECHONK.to_string(), 4),
        (JET_ENERGY.to_string(), 4),
        (FIGHTING.to_string(), 52),
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let active = s.state().players[0].active.as_ref().unwrap().stack[0];
    let jet = in_hand(&s, JET_ENERGY)[0];
    let fighting = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy {
        card: jet,
        onto: active,
    })
    .unwrap();
    assert_eq!(
        last_changes(&s),
        [ChangeKind::Move {
            cards: vec![jet],
            to: at(Zone::Attached { on: active }),
        }]
    );
    assert_eq!(
        offered(
            &s,
            &Command::AttachEnergy {
                card: fighting,
                onto: active
            }
        ),
        Some(Err(Reason::EnergyAlreadyAttached))
    );
    // It provides nothing, so not even Rear Kick's {C}.
    assert_eq!(
        offered(&s, &Command::Attack { attack: 0 }),
        Some(Err(Reason::AttackCostNotMet))
    );
    assert_checks(&s);
}

/// Abra (TWM-80): the Teleporter Ability ("Once during your turn, if this Pokémon is in the
/// Active Spot, you may shuffle it and all attached cards into your deck."), and Beam {P} 10.
const ABRA: &str = "TWM-80";
const PSYCHIC: &str = "MEE-5";
/// Fezandipiti ex (ASC-142): the Flip the Script Ability, and Cruel Arrow {C}{C}{C}: "This
/// attack does 100 damage to 1 of your opponent's Pokémon. (…)"
const FEZANDIPITI_EX: &str = "ASC-142";
const DARKNESS: &str = "MEE-7";

#[test]
fn an_unsupported_ability_is_not_offered_but_a_supported_attack_works() {
    unsupported(ABRA);
    let mut s = testing::attacker_ready(ABRA, PSYCHIC, 1);
    let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
    assert_eq!(
        offered(&s, &Command::UseAbility { pokemon: abra }),
        Some(Err(Reason::AbilityUnsupported))
    );
    let target = testing::opponents_active(&s);
    assert_eq!(
        testing::attack(&mut s, 0),
        [ChangeKind::Damage {
            pokemon: target,
            amount: 10
        }]
    );
}

#[test]
fn an_unsupported_pokemons_attack_and_ability_are_not_offered() {
    unsupported(FEZANDIPITI_EX);
    let s = testing::attacker_ready(FEZANDIPITI_EX, DARKNESS, 1);
    let fezandipiti = s.state().players[0].active.as_ref().unwrap().stack[0];
    assert_eq!(
        offered(&s, &Command::UseAbility { pokemon: fezandipiti }),
        Some(Err(Reason::AbilityUnsupported))
    );
    assert_eq!(
        offered(&s, &Command::Attack { attack: 0 }),
        Some(Err(Reason::AttackUnsupported))
    );
}
