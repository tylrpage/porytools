//! Turns, after the setup: the draw for turn, the turn player's commands (Bench a Basic,
//! attach Energy, evolve, retreat, attack), the end of the turn. Asleep and Paralyzed stop
//! attacking and retreating; a Confused attacker flips a coin first. After each turn,
//! Pokémon Checkup's Special Conditions block.
//! The passive opponent's turn is the draw, then the end of the turn. A player who can't draw
//! for turn loses (deck-out).
//!
//! As in the setup, what comes next is worked out from the history (`next`), so a session
//! opened at any node of a turn goes on from there.

use crate::card_data::{Attack, Card, Damage, Kind};
use std::borrow::Cow;
use std::cmp::Ordering;

use crate::cards::{self, Script};
use crate::game::action::{ActionKind, ChangeKind, Coin, ConditionKind, EndReason, Loc, Zone};
use crate::game::queries::{
    bench_limit, devolved_this_turn, energy_attached_this_turn, paralysis_ends, play_turns,
    retreated_this_turn,
};
use crate::game::state::Conditions;
use crate::game::{Id, Player, Viewer};

use super::Effect;
use super::setup::{at, cards, queue};
use super::{
    Chance, ChanceKind, Choice, ChoiceKind, Command, EngineError, Input, Outcome, Pause, Pick, Reason,
    Session, Step,
};

/// The next step once the setup is done; `None` once the game is over.
pub(super) fn next(s: &Session) -> Option<Step> {
    let state = &s.state;
    if state.result.is_some() {
        return None;
    }
    if let Some(step) = super::trigger::next(s) {
        return Some(step);
    }
    // The phase comes from the latest action that changes it. Actions after it (a Knock Out,
    // prizes, a promote) don't: an imported record writes those apart from the attack or
    // Checkup that caused them.
    let latest = state.history.iter().rev().find(|e| {
        matches!(
            e.action.kind,
            ActionKind::RevealStart
                | ActionKind::StartTurn { .. }
                | ActionKind::Attack { .. }
                | ActionKind::EndTurn { .. }
                | ActionKind::Checkup
        )
    });
    // The check ladder after each complete action and after Checkup (`next` runs only when
    // no action is in progress): Knock Outs, then the prizes and the win check, then promoting.
    if !knocked_out(s).is_empty() {
        return Some(Step::KnockOuts);
    }
    if let Some(step) = missing_active(s) {
        return Some(step);
    }
    let latest = latest?;
    Some(match &latest.action.kind {
        ActionKind::RevealStart => Step::StartTurn {
            player: state.first_player?,
        },
        ActionKind::EndTurn { player } => Step::Checkup { player: *player },
        // Checkup comes after the turn it ends, before the next one starts.
        ActionKind::Checkup => Step::StartTurn {
            player: 1 - state.turn_player()?,
        },
        // Attacking ends the turn, unless the Pokémon may attack twice (Festival Lead).
        ActionKind::Attack { player, .. } if second_attack_open(s, *player) => Step::Main { player: *player },
        ActionKind::Attack { player, .. } => Step::EndTurn { player: *player },
        _ => Step::Main {
            player: state.turn_player()?,
        },
    })
}

/// The Pokémon (by bottom card) of each attack the player used this turn, in order.
fn attacks_this_turn(s: &Session, player: Player) -> Vec<Id> {
    s.state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == s.state.turn)
        .filter_map(|step| match step.action.kind {
            ActionKind::Attack {
                player: p, pokemon, ..
            } if p == player => Some(pokemon),
            _ => None,
        })
        .collect()
}

/// Whether the player, having attacked once this turn, may attack again (`docs/engine.md`, "A
/// second attack"): the Pokémon that attacked is still the Active and a modifier that works
/// lets it attack twice (Festival Lead with Festival Grounds in play).
fn second_attack_open(s: &Session, player: Player) -> bool {
    let [attacker] = attacks_this_turn(s, player)[..] else {
        return false;
    };
    let active = s.state.players[player as usize]
        .active
        .as_ref()
        .map(|pk| pk.stack[0]);
    active == Some(attacker) && super::continuous::second_attack(s, attacker)
}

/// The check ladder's last rungs once the setup is done: a player without an Active promotes
/// one of their Benched Pokémon, or loses with none. When both must, the player whose turn
/// would be next goes first (owner ruling).
fn missing_active(s: &Session) -> Option<Step> {
    let turn_player = s.state.turn_player()?;
    [1 - turn_player, turn_player].into_iter().find_map(|player| {
        let me = &s.state.players[player as usize];
        match (&me.active, me.bench.is_empty()) {
            (Some(_), _) => None,
            (None, false) => Some(Step::Promote { player }),
            (None, true) => Some(Step::NoPokemon { player }),
        }
    })
}

fn promote(s: &mut Session, player: Player, pokemon: Id) -> Result<(), EngineError> {
    s.begin(ActionKind::Promote { player, pokemon })?;
    s.change(ChangeKind::Move {
        cards: vec![pokemon],
        to: at(Zone::Active),
    })?;
    s.finish()
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::StartTurn { player } => {
            s.begin(ActionKind::StartTurn { player })?;
            if s.state.players[player as usize].deck.size() > 0 {
                queue(s, [cards(player, 1, Zone::Hand), Step::Finish]);
                return Ok(None);
            }
            // No card to draw for turn: that player loses.
            s.finish()?;
            s.begin(ActionKind::EndGame {
                winner: Some(1 - player),
                reason: EndReason::DeckOut,
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::Main { player } if s.passive == Some(player) => {
            s.queue.push_front(Step::EndTurn { player });
            Ok(None)
        }
        Step::Main { player } => {
            // Which Abilities work decides the commands: a cycle of removers is never guessed.
            if super::continuous::ability_removal(s).is_err() {
                return Err(EngineError::Unsupported("Abilities that would remove each other"));
            }
            Ok(Some(Pause::Commands(player)))
        }
        Step::PlayBasic { player, card } => {
            s.begin(ActionKind::PlayBasic { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Bench),
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::AttachEnergy { player, card, onto } => {
            let onto = bottom(s, player, onto);
            s.begin(ActionKind::AttachEnergy { player, card, onto })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Attached { on: onto }),
            })?;
            // An attach trigger runs inside this action, which its last step finishes.
            let trigger = super::effect::attach_steps(s, player, card, onto);
            if trigger.is_empty() {
                s.finish()?;
            }
            for step in trigger.into_iter().rev() {
                s.queue.push_front(step);
            }
            Ok(None)
        }
        Step::Evolve { player, card, onto } => {
            let onto = bottom(s, player, onto);
            s.begin(ActionKind::Evolve { player, card, onto })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Stack { on: onto }),
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::Retreat { player, to } => match retreat_ways(s, player) {
            RetreatWays::Choice(choice) => s.wait(step, Pause::Choice(choice)),
            RetreatWays::One(energy) => {
                s.queue.push_front(Step::PayRetreat { player, to, energy });
                Ok(None)
            }
            RetreatWays::None => unreachable!("checked"),
        },
        Step::PayRetreat { player, to, energy } => {
            let pokemon = s.state.players[player as usize]
                .active
                .as_ref()
                .expect("checked")
                .stack[0];
            let to = bottom(s, player, to);
            s.begin(ActionKind::Retreat { player, pokemon, to })?;
            if !energy.is_empty() {
                s.change(ChangeKind::Move {
                    cards: energy,
                    to: at(Zone::Discard),
                })?;
            }
            s.change(ChangeKind::Switch { player, bench: to })?;
            s.finish()?;
            Ok(None)
        }
        Step::Attack { player, attack } => {
            let me = &s.state.players[player as usize];
            let active = me.active.as_ref().expect("checked");
            let (pokemon, confused) = (
                active.stack[0],
                active.conditions.rotation == Some(ConditionKind::Confused),
            );
            s.begin(ActionKind::Attack {
                player,
                pokemon,
                attack,
                from: None,
            })?;
            if confused {
                // "Flip a coin before attacking": a chance, rolled or called.
                let chance = Chance {
                    kind: ChanceKind::CoinFlip,
                    pool: Vec::new(),
                    unknown: None,
                };
                return s.wait(Step::ConfusionFlip { player, attack }, Pause::Chance(chance));
            }
            s.queue.push_front(Step::Resolve { player, attack });
            Ok(None)
        }
        Step::Resolve { player, attack } => {
            let script = attack_script(s, player, attack);
            // "If …, this attack does nothing": no damage, no text; the turn still ends.
            if let Some(condition) = script.as_ref().and_then(|sc| sc.rules.unless)
                && !condition.holds(s, player, active_bottom(s, player))
            {
                s.queue.push_front(Step::Finish);
                return Ok(None);
            }
            // An attack whose damage isn't a flat number places it from its text's
            // `AttackDamage` step (checked: `cards::attack_script`).
            let worked_out = script
                .iter()
                .flat_map(|sc| sc.steps.iter())
                .any(|e| matches!(e, Effect::AttackDamage { .. }));
            if !worked_out {
                let damage = active_attack(s, player, attack)
                    .and_then(|a| a.damage)
                    .map_or(0, |d| match d {
                        Damage::Flat(n) => n,
                        _ => unreachable!("checked: only printed flat damage"),
                    });
                let damage = attack_damage(s, player, attack, damage);
                hit_defending(s, player, damage)?;
            }
            // Then the attack's text, inside the same action.
            s.queue.push_front(Step::Finish);
            for effect in script.iter().flat_map(|sc| sc.steps.iter()).rev() {
                s.queue.push_front(Step::Effect {
                    player,
                    effect: effect.clone(),
                });
            }
            Ok(None)
        }
        Step::EndTurn { player } => {
            s.begin(ActionKind::EndTurn { player })?;
            s.finish()?;
            Ok(None)
        }
        Step::Checkup { player } => {
            let block = checkup_block(s, player);
            if block.is_empty() {
                s.queue.push_front(Step::StartTurn { player: 1 - player });
                return Ok(None);
            }
            s.begin(ActionKind::Checkup)?;
            s.queue.push_front(Step::Finish);
            for step in block.into_iter().rev() {
                s.queue.push_front(step);
            }
            Ok(None)
        }
        Step::CheckupCounters { pokemon, count } => {
            s.change(ChangeKind::Counters { pokemon, count })?;
            Ok(None)
        }
        Step::CheckupFlip { .. } => {
            let chance = Chance {
                kind: ChanceKind::CoinFlip,
                pool: Vec::new(),
                unknown: None,
            };
            s.wait(step, Pause::Chance(chance))
        }
        Step::Recover { pokemon, condition } => {
            s.change(recovers(pokemon, condition))?;
            Ok(None)
        }
        Step::KnockOuts => {
            knock_out(s)?;
            Ok(None)
        }
        Step::TakePrizes { player, count } => take_prizes(s, step, player, count),
        Step::WinCheck { took } => {
            win_check(s, took)?;
            Ok(None)
        }
        Step::Promote { player } => {
            let bench: Vec<Id> = s.state.players[player as usize]
                .bench
                .iter()
                .map(|pk| pk.stack[0])
                .collect();
            if let [only] = bench[..] {
                promote(s, player, only)?;
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Promote,
                options: bench.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::NoPokemon { player } => {
            s.begin(ActionKind::EndGame {
                winner: Some(1 - player),
                reason: EndReason::NoPokemon,
            })?;
            s.finish()?;
            Ok(None)
        }
        step => unreachable!("{step:?} isn't a turn step"),
    }
}

/// The commands to check during a turn: each hand card to the Bench, each Energy card and
/// each Evolution card in the hand onto each of your Pokémon, a retreat to each Benched
/// Pokémon, the Active's attacks, and ending the turn.
pub(super) fn candidates(s: &Session, player: Player) -> Vec<Command> {
    // After an attack, only a second one or ending the turn.
    if !attacks_this_turn(s, player).is_empty() {
        let attacks = active_card(s, player).map_or(0, |c| c.attacks.len() as u8);
        let mut commands: Vec<Command> = (0..attacks).map(|attack| Command::Attack { attack }).collect();
        commands.push(Command::EndTurn);
        return commands;
    }
    let hand = &s.state.players[player as usize].hand;
    let mut commands: Vec<Command> = hand.iter().map(|&card| Command::PlayBasic { card }).collect();
    for &card in hand {
        if s.card(card).is_some_and(|c| c.kind == Kind::Energy) {
            for onto in in_play(s, player) {
                commands.push(Command::AttachEnergy { card, onto });
            }
        }
    }
    for &card in hand {
        if s.card(card).is_some_and(|c| c.kind == Kind::Trainer) {
            commands.push(Command::PlayCard { card });
        }
    }
    for &card in hand {
        if s.card(card).is_some_and(|c| c.evolves_from.is_some()) {
            for onto in in_play(s, player) {
                commands.push(Command::Evolve { card, onto });
            }
        }
    }
    for pokemon in in_play(s, player) {
        if top_card(s, player, pokemon).is_some_and(|c| !c.abilities.is_empty()) {
            commands.push(Command::UseAbility { pokemon });
        }
    }
    if super::effect::stadium_use(s).is_ok() {
        commands.push(Command::UseStadium);
    }
    for pk in &s.state.players[player as usize].bench {
        commands.push(Command::Retreat { to: pk.stack[0] });
    }
    if let Some(card) = active_card(s, player) {
        commands.extend((0..card.attacks.len() as u8).map(|attack| Command::Attack { attack }));
    }
    commands.push(Command::EndTurn);
    commands
}

/// The card data of the player's Active Pokémon (its top card).
fn active_card<'a>(s: &'a Session, player: Player) -> Option<&'a Card> {
    let pk = s.state.players[player as usize].active.as_ref()?;
    s.card(*pk.stack.last()?)
}

fn active_attack<'a>(s: &'a Session, player: Player, attack: u8) -> Option<&'a Attack> {
    active_card(s, player)?.attacks.get(attack as usize)
}

/// The opponent's Active takes `damage` (none when it comes to 0).
fn hit_defending(s: &mut Session, player: Player, damage: u32) -> Result<(), EngineError> {
    let target = s.state.players[1 - player as usize]
        .active
        .as_ref()
        .map(|pk| pk.stack[0]);
    if let (Some(target), true) = (target, damage > 0) {
        s.change(ChangeKind::Damage {
            pokemon: target,
            amount: damage,
        })?;
    }
    Ok(())
}

/// An `AttackDamage` step's damage (`docs/engine.md`, "Non-flat damage"): step 1 of the
/// damage order from the attack's printed sign and `worked` (its per amount times its count),
/// "20×" `worked`, "20+" the printed damage + `worked`, "150-" the printed damage − `worked`
/// (not below 0); then the rest of the order, and the opponent's Active takes it. The attack
/// is the one being built.
pub(super) fn place_attack_damage(s: &mut Session, player: Player, worked: u32) -> Result<(), EngineError> {
    let attack = match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::Attack { attack, .. }) => *attack,
        _ => return Err(EngineError::Unsupported("an attack's damage outside an attack")),
    };
    let base = match active_attack(s, player, attack).and_then(|a| a.damage) {
        Some(Damage::Times(_)) => worked,
        Some(Damage::Plus(n)) => n + worked,
        Some(Damage::Minus(n)) => n.saturating_sub(worked),
        Some(Damage::Flat(_)) | None => {
            return Err(EngineError::Unsupported(
                "a worked-out damage on an attack printing a flat number",
            ));
        }
    };
    let damage = attack_damage(s, player, attack, base);
    hit_defending(s, player, damage)
}

/// The damage an attack by the player's Active does to the opponent's Active, in the
/// rulebook's order (`docs/engine.md`, Modifiers; `damage`): 1. base damage, 2. effects on
/// the attacker (the modifiers in force and this turn's boosts, `more_damage_this_turn`),
/// 3. Weakness (×2), 4. Resistance (−30), 5. effects on the Defending Pokémon, 6. prevention;
/// never below 0, less the steps the attack's own rules skip (`Steps::under`). Only an attack
/// that does damage: a base of 0 stays 0.
fn attack_damage(s: &Session, player: Player, attack: u8, base: u32) -> u32 {
    if base == 0 {
        return 0;
    }
    let (Some(attacker), Some(defender)) = (
        s.state.players[player as usize]
            .active
            .as_ref()
            .map(|pk| pk.stack[0]),
        s.state.players[1 - player as usize]
            .active
            .as_ref()
            .map(|pk| pk.stack[0]),
    ) else {
        return base;
    };
    let name = active_attack(s, player, attack).map_or("", |a| a.name.as_str());
    let rules = attack_script(s, player, attack)
        .map(|sc| sc.rules.clone())
        .unwrap_or_default();
    let steps = super::damage::steps(
        s,
        player,
        attacker,
        name,
        defender,
        more_damage_this_turn(s, player),
        &rules,
    );
    super::damage::order(base, &steps)
}

/// The extra damage the player's attacks do this turn: each `playCard` of theirs this turn
/// whose card file has a "during this turn, your Pokémon's attacks do N more damage" step
/// adds its N (they stack). Only a step the card always runs (not under a condition or a
/// coin flip).
fn more_damage_this_turn(s: &Session, player: Player) -> u32 {
    s.state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == s.state.turn)
        .filter_map(|step| match step.action.kind {
            ActionKind::PlayCard { player: p, card } if p == player => s.card(card),
            _ => None,
        })
        .filter_map(|card| cards::of(&card.id)?.effect.script())
        .flat_map(|script| &script.steps)
        .map(|step| match step {
            Effect::MoreDamageThisTurn { amount } => *amount,
            _ => 0,
        })
        .sum()
}

/// The effect of the Active's attack at `position`, if the engine can run it
/// (`cards::attack_script`: a card file's, vanilla, or a template's).
fn attack_script(s: &Session, player: Player, position: u8) -> Option<Cow<'static, Script>> {
    cards::attack_script(active_card(s, player)?, position as usize)
}

/// The cost of the Active's attack at `position`, with the continuous effects that apply
/// (`docs/engine.md`, "Cost modifiers").
fn attack_cost(s: &Session, player: Player, position: u8) -> Vec<String> {
    super::continuous::attack_cost(s, player, position).unwrap_or_default()
}

/// Whether the Active's attached Energy pays the cost: a matching of the units each card
/// provides (`cards::energy_provided`) to the symbols, typed symbols by a unit of their type
/// and {C} by any unit left over.
fn cost_met(s: &Session, player: Player, cost: &[String]) -> bool {
    let units: Vec<cards::Unit> = attached_units(s, player)
        .into_iter()
        .flat_map(|(_, u)| u)
        .collect();
    cards::pays_cost(&units, cost)
}

/// Each Energy card attached to the Active that provides something, with its units.
fn attached_units(s: &Session, player: Player) -> Vec<(Id, Vec<cards::Unit>)> {
    let (Some(pk), Some(holder)) = (&s.state.players[player as usize].active, active_card(s, player)) else {
        return Vec::new();
    };
    pk.attached
        .iter()
        .filter_map(|&id| Some((id, cards::energy_provided(s.card(id)?, holder))))
        .filter(|(_, units)| !units.is_empty())
        .collect()
}

/// The player's Pokémon in play, by their bottom card: the Active first, then the Bench.
pub(super) fn in_play(s: &Session, player: Player) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
}

/// The card data of the top card of the player's Pokémon that `card` is part of.
fn top_card<'a>(s: &'a Session, player: Player, card: Id) -> Option<&'a Card> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&card))?;
    s.card(*pk.stack.last()?)
}

/// The bottom card of the player's Pokémon that `card` is part of: how records name a
/// Pokémon.
pub(super) fn bottom(s: &Session, player: Player, card: Id) -> Id {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&card))
        .map_or(card, |pk| pk.stack[0])
}

/// Whether the card is in one of the player's Pokémon's stacks.
fn is_in_play(s: &Session, player: Player, card: Id) -> bool {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .any(|pk| pk.stack.contains(&card))
}

pub(super) fn check(s: &Session, player: Player, command: &Command) -> Result<(), Reason> {
    let me = &s.state.players[player as usize];
    // After an attack the turn goes on only for a second one (Festival Lead).
    if !matches!(command, Command::EndTurn | Command::PlaceStart { .. })
        && !attacks_this_turn(s, player).is_empty()
        && !(matches!(command, Command::Attack { .. }) && second_attack_open(s, player))
    {
        return Err(Reason::AlreadyAttacked);
    }
    match *command {
        Command::PlayBasic { card } => {
            if !me.hand.contains(&card) {
                return Err(Reason::NotInHand);
            }
            if !s.card(card).is_some_and(|c| c.is_basic_pokemon()) {
                return Err(Reason::NotBasic);
            }
            if me.bench.len() >= bench_limit(&s.state, player) {
                return Err(Reason::BenchFull);
            }
            Ok(())
        }
        Command::AttachEnergy { card, onto } => {
            if !me.hand.contains(&card) {
                return Err(Reason::NotInHand);
            }
            if !s.card(card).is_some_and(|c| c.kind == Kind::Energy) {
                return Err(Reason::NotEnergy);
            }
            if !is_in_play(s, player, onto) {
                return Err(Reason::NotInPlay);
            }
            if energy_attached_this_turn(&s.state, player) {
                return Err(Reason::EnergyAlreadyAttached);
            }
            Ok(())
        }
        Command::Evolve { card, onto } => {
            if !me.hand.contains(&card) {
                return Err(Reason::NotInHand);
            }
            if !is_in_play(s, player, onto) {
                return Err(Reason::NotInPlay);
            }
            let from = s.card(card).and_then(|c| c.evolves_from.as_deref());
            let top = top_card(s, player, onto).map(|c| c.name.as_str());
            if from.is_none() || from != top {
                return Err(Reason::DoesNotEvolveFrom);
            }
            can_evolve_now(s, onto)
        }
        Command::Retreat { to } => {
            if me.active.is_none() {
                return Err(Reason::NoActive);
            }
            if !me.bench.iter().any(|pk| pk.stack.contains(&to)) {
                return Err(Reason::NotOnBench);
            }
            stopped_by_condition(s, player)?;
            if super::lockout::lockouts(s, player).retreat_locked(active_bottom(s, player)) {
                return Err(Reason::RetreatLockedOut);
            }
            if retreated_this_turn(&s.state, player) {
                return Err(Reason::AlreadyRetreated);
            }
            if matches!(retreat_ways(s, player), RetreatWays::None) {
                return Err(Reason::RetreatCostNotMet);
            }
            Ok(())
        }
        Command::Attack { attack } => {
            if me.active.is_none() {
                return Err(Reason::NoActive);
            }
            if active_attack(s, player, attack).is_none() {
                return Err(Reason::NotAnOption);
            }
            // Global turn 1 is the first player's first turn.
            if s.state.turn == 1 {
                return Err(Reason::FirstTurnGoingFirst);
            }
            stopped_by_condition(s, player)?;
            if attack_locked(s, player, attack) {
                return Err(Reason::AttackLockedOut);
            }
            if attack_script(s, player, attack).is_none() {
                return Err(Reason::AttackUnsupported);
            }
            if !cost_met(s, player, &attack_cost(s, player, attack)) {
                return Err(Reason::AttackCostNotMet);
            }
            Ok(())
        }
        Command::PlayCard { card } => super::effect::check_play(s, player, card),
        Command::UseAbility { pokemon } => super::effect::check_ability(s, player, pokemon),
        Command::UseStadium => super::effect::check_stadium_use(s, player),
        Command::EndTurn => Ok(()),
        Command::PlaceStart { .. } => Err(Reason::NotNow),
    }
}

/// The checks of an attack that a player's board decides, leaving out the going-first turn 1
/// rule and whether the engine can run the attack's text.
pub(super) fn attack_ready(s: &Session, player: Player, attack: u8) -> bool {
    if active_attack(s, player, attack).is_none() {
        return false;
    }
    stopped_by_condition(s, player).is_ok()
        && !attack_locked(s, player, attack)
        && cost_met(s, player, &attack_cost(s, player, attack))
}

/// The bottom card of the player's Active (checked to be there).
fn active_bottom(s: &Session, player: Player) -> Id {
    s.state.players[player as usize]
        .active
        .as_ref()
        .expect("checked")
        .stack[0]
}

/// Whether a lockout from last turn's attacks stops the Active's attack at `position`
/// (`lockout::lockouts`).
fn attack_locked(s: &Session, player: Player, position: u8) -> bool {
    let Some(name) = active_attack(s, player, position).map(|a| a.name.as_str()) else {
        return false;
    };
    super::lockout::lockouts(s, player).attack_locked(active_bottom(s, player), name)
}

/// Asleep and Paralyzed stop the Active from attacking and retreating.
fn stopped_by_condition(s: &Session, player: Player) -> Result<(), Reason> {
    let rotation = s.state.players[player as usize]
        .active
        .as_ref()
        .and_then(|pk| pk.conditions.rotation);
    match rotation {
        Some(ConditionKind::Asleep) => Err(Reason::Asleep),
        Some(ConditionKind::Paralyzed) => Err(Reason::Paralyzed),
        _ => Ok(()),
    }
}

/// The timing rules for evolving the Pokémon that `onto` is part of, by any means (Rare
/// Candy too): not on either player's first turn, not the turn it was put into play, and not
/// twice in a turn.
pub(super) fn can_evolve_now(s: &Session, onto: Id) -> Result<(), Reason> {
    // Global turns 1 and 2 are each player's first turn.
    if s.state.turn <= 2 {
        return Err(Reason::FirstTurn);
    }
    // `entered_play_turn` and `last_evolved_turn`, read in one pass.
    let turns = play_turns(&s.state, onto);
    if turns.map(|(entered, _)| entered) == Some(s.state.turn) {
        return Err(Reason::PutIntoPlayThisTurn);
    }
    if turns.and_then(|(_, evolved)| evolved) == Some(s.state.turn) {
        return Err(Reason::EvolvedThisTurn);
    }
    if devolved_this_turn(&s.state, onto) {
        return Err(Reason::DevolvedThisTurn);
    }
    Ok(())
}

/// A paused turn step, given the driver's answer.
pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    match (step, input) {
        (Step::Retreat { player, to }, Input::Picks(picks)) => {
            let energy = picks
                .into_iter()
                .map(|p| match p {
                    Pick::Card(id) => id,
                    p => unreachable!("{p:?} isn't an Energy card"),
                })
                .collect();
            s.queue.push_front(Step::PayRetreat { player, to, energy });
        }
        (Step::ConfusionFlip { player, attack }, Input::Outcome(Outcome::Coin(result))) => {
            s.change(ChangeKind::CoinFlip { result })?;
            match result {
                Coin::Heads => s.queue.push_front(Step::Resolve { player, attack }),
                // Tails: the attack does nothing else, and the Pokémon puts 3 damage
                // counters on itself.
                Coin::Tails => {
                    let pokemon = s.state.players[player as usize]
                        .active
                        .as_ref()
                        .expect("the attacker")
                        .stack[0];
                    s.change(ChangeKind::Counters { pokemon, count: 3 })?;
                    s.finish()?;
                }
            }
        }
        (Step::CheckupFlip { pokemon, condition }, Input::Outcome(Outcome::Coin(result))) => {
            s.change(ChangeKind::CoinFlip { result })?;
            if result == Coin::Heads {
                s.change(recovers(pokemon, condition))?;
            }
        }
        (Step::TakePrizes { player, count }, Input::Outcome(Outcome::Cards(prints))) => {
            take_prizes_named(s, player, count, &prints)?;
        }
        (Step::Promote { player }, Input::Picks(picks)) => match picks[..] {
            [Pick::Card(pokemon)] => promote(s, player, pokemon)?,
            _ => unreachable!("a promote picks 1 Benched Pokémon"),
        },
        (step, _) => unreachable!("{step:?} got an answer it didn't ask for"),
    }
    Ok(())
}

/// The Pokémon in play (by bottom card, with their owner) whose damage is at least their HP
/// after its modifiers (`continuous::hp`), the turn player's first. A Pokémon with no HP (the
/// placeholder) is never Knocked Out.
fn knocked_out(s: &Session) -> Vec<(Player, Id)> {
    let Some(turn_player) = s.state.turn_player() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for player in [turn_player, 1 - turn_player] {
        let me = &s.state.players[player as usize];
        for pk in me.active.iter().chain(&me.bench) {
            let hp = super::continuous::hp(s, pk.stack[0]);
            if hp.is_some_and(|hp| pk.counters * 10 >= hp) {
                out.push((player, pk.stack[0]));
            }
        }
    }
    out
}

/// The check ladder (`docs/engine.md`, "The loop"), after a complete action or Checkup: every
/// Pokémon with damage at least its HP is Knocked Out (`knockOut`: it and its attached cards to
/// the discard pile), then each player takes the Prize cards owed (`TakePrizes`:
/// `continuous::prizes_owed`, read from every Pokémon Knocked Out before any leaves play), then
/// a player who took their last wins (`WinCheck`). Promoting, and losing with no Pokémon, come
/// after (`missing_active`).
fn knock_out(s: &mut Session) -> Result<(), EngineError> {
    let mut owed = [0u32; 2];
    let out = knocked_out(s);
    for &(owner, pokemon) in &out {
        owed[1 - owner as usize] += super::continuous::prizes_owed(s, pokemon);
    }
    for (owner, pokemon) in out {
        let me = &s.state.players[owner as usize];
        let pk = me
            .active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack[0] == pokemon)
            .expect("in play");
        let cards: Vec<Id> = pk.attached.iter().chain(&pk.stack).copied().collect();
        s.begin(ActionKind::KnockOut { pokemon })?;
        s.change(ChangeKind::Move {
            cards,
            to: at(Zone::Discard),
        })?;
        s.finish()?;
    }
    let mut took = [false; 2];
    let mut steps = Vec::new();
    for taker in [0u8, 1] {
        let left = s.state.players[taker as usize].prizes.len() as u32;
        let count = owed[taker as usize].min(left);
        if count > 0 {
            took[taker as usize] = true;
            steps.push(Step::TakePrizes { player: taker, count });
        }
    }
    if took.contains(&true) {
        steps.push(Step::WinCheck { took });
    }
    for step in steps.into_iter().rev() {
        s.queue.push_front(step);
    }
    Ok(())
}

/// The player takes `count` of their Prize cards. Prize cards are face down, so which they get
/// is chance over their whole prize set (`ChanceKind::TakePrizes`), rolled or called; the cards
/// known only by inference are part of it. Cards the viewer can't know (the opponent's in a
/// record from your view, the passive opponent's) go to the hand as unknown instances without
/// a pause, as do the viewer's own once `take_prizes_unseen` is set. A take with one possible
/// outcome doesn't pause either.
fn take_prizes(
    s: &mut Session,
    step: Step,
    player: Player,
    count: u32,
) -> Result<Option<Pause>, EngineError> {
    let prizes = s.state.players[player as usize].prizes.clone();
    let known: Vec<Option<&str>> = prizes.iter().map(|&id| s.state.print_of(id)).collect();
    let theirs_seen = s.record.viewpoint == Viewer::Player(player);
    if known.iter().all(Option::is_none) && (!theirs_seen || s.prizes_unseen) {
        take_prizes_unseen(s, player, count)?;
        return Ok(None);
    }
    if s.prizes_unseen && theirs_seen {
        // Face-down ones first: they go to the hand unknown, the known ones stay put.
        let face_down = known.iter().filter(|k| k.is_none()).count();
        if face_down >= count as usize {
            take_prizes_unseen(s, player, count)?;
            return Ok(None);
        }
        return Err(EngineError::Unsupported(
            "Prize cards the record knows, taken in an analysis (it never counts them)",
        ));
    }
    let chance = if known.iter().all(Option::is_some) {
        let mut pool: crate::game::record::Contents = Vec::new();
        for print in known.into_iter().flatten() {
            match pool.iter_mut().find(|(p, _)| p == print) {
                Some(entry) => entry.1 += 1,
                None => pool.push((print.to_string(), 1)),
            }
        }
        Chance {
            kind: ChanceKind::TakePrizes { player, count },
            pool,
            unknown: None,
        }
    } else if known.iter().any(Option::is_some) {
        return Err(EngineError::Unsupported(
            "taking Prize cards when the record knows some of them and not others",
        ));
    } else {
        match s.chance_as_they_knew(player, ChanceKind::TakePrizes { player, count })? {
            Some(chance) => chance,
            None => {
                return Err(EngineError::Unsupported(
                    "taking Prize cards from a deck whose decklist the session doesn't know",
                ));
            }
        }
    };
    let outcomes = chance.outcomes();
    if let [(Outcome::Cards(prints), _)] = &outcomes[..] {
        take_prizes_named(s, player, count, prints)?;
        return Ok(None);
    }
    s.wait(step, Pause::Chance(chance))
}

/// Takes `count` of the player's prizes as they are: unknown instances stay unknown.
pub(super) fn take_prizes_unseen(s: &mut Session, player: Player, count: u32) -> Result<(), EngineError> {
    let prizes = s.state.players[player as usize].prizes.clone();
    // The unknown ones first: a known one would count as seen.
    let mut order: Vec<Id> = prizes
        .iter()
        .copied()
        .filter(|&id| s.state.print_of(id).is_none())
        .collect();
    order.extend(
        prizes
            .iter()
            .copied()
            .filter(|&id| s.state.print_of(id).is_some()),
    );
    s.begin(ActionKind::TakePrizes { player, count })?;
    s.change(ChangeKind::Move {
        cards: order[..count as usize].to_vec(),
        to: Loc {
            zone: Zone::Hand,
            player: Some(player),
        },
    })?;
    s.finish()
}

/// Takes the prizes with these prints: known instances of them first, else unknown ones,
/// revealed to the player as they're taken (as the importer writes a prize named in the log).
fn take_prizes_named(
    s: &mut Session,
    player: Player,
    count: u32,
    prints: &[String],
) -> Result<(), EngineError> {
    let mut left = s.state.players[player as usize].prizes.clone();
    let mut taken = Vec::new();
    let mut reveal = std::collections::BTreeMap::new();
    for print in prints {
        let i = match left
            .iter()
            .position(|&id| s.state.print_of(id) == Some(print.as_str()))
        {
            Some(i) => i,
            None => {
                let i = left
                    .iter()
                    .position(|&id| s.state.print_of(id).is_none())
                    .expect("a called outcome is possible");
                reveal.insert(left[i], print.clone());
                i
            }
        };
        taken.push(left.remove(i));
    }
    s.begin(ActionKind::TakePrizes { player, count })?;
    if !reveal.is_empty() {
        s.change(ChangeKind::Reveal {
            cards: reveal,
            to: Viewer::Player(player),
        })?;
    }
    s.change(ChangeKind::Move {
        cards: taken,
        to: Loc {
            zone: Zone::Hand,
            player: Some(player),
        },
    })?;
    s.finish()
}

/// A player wins by taking their last Prize card, or when the opponent has no Pokémon in
/// play. If both win, the one who wins both ways wins; else it's a tie.
fn win_check(s: &mut Session, took: [bool; 2]) -> Result<(), EngineError> {
    let took_last = [0, 1].map(|p| took[p] && s.state.players[p].prizes.is_empty());
    if !took_last.contains(&true) {
        return Ok(());
    }
    let no_pokemon = |p: usize| s.state.players[p].active.is_none() && s.state.players[p].bench.is_empty();
    let ways = |p: usize| took_last[p] as u32 + no_pokemon(1 - p) as u32;
    let winner = match (ways(0), ways(1)) {
        (a, b) if a > b => Some(0),
        (a, b) if b > a => Some(1),
        _ => None,
    };
    s.begin(ActionKind::EndGame {
        winner,
        reason: EndReason::Prizes,
    })?;
    s.finish()
}

/// Pokémon Checkup's Special Conditions block, in the rulebook's order: Poisoned (1 damage
/// counter), Burned (2 damage counters, then a flip: heads, it recovers), Asleep (a flip:
/// heads, it wakes up), Paralyzed (it recovers after its owner's next turn, the
/// `paralysis_ends` query). For each condition, the Active of the player whose turn just
/// ended goes first. Only Active Pokémon can have Special Conditions.
fn checkup_block(s: &Session, player: Player) -> Vec<Step> {
    let actives: Vec<(Id, Conditions)> = [player, 1 - player]
        .into_iter()
        .filter_map(|p| s.state.players[p as usize].active.as_ref())
        .map(|pk| (pk.stack[0], pk.conditions))
        .collect();
    let mut block = Vec::new();
    for &(pokemon, c) in &actives {
        if c.poisoned {
            block.push(Step::CheckupCounters { pokemon, count: 1 });
        }
    }
    for &(pokemon, c) in &actives {
        if c.burned {
            block.push(Step::CheckupCounters { pokemon, count: 2 });
            block.push(Step::CheckupFlip {
                pokemon,
                condition: ConditionKind::Burned,
            });
        }
    }
    for &(pokemon, c) in &actives {
        if c.rotation == Some(ConditionKind::Asleep) {
            block.push(Step::CheckupFlip {
                pokemon,
                condition: ConditionKind::Asleep,
            });
        }
    }
    for &(pokemon, c) in &actives {
        if c.rotation == Some(ConditionKind::Paralyzed)
            && paralysis_ends(&s.state, pokemon).is_none_or(|turn| turn <= s.state.turn)
        {
            block.push(Step::Recover {
                pokemon,
                condition: ConditionKind::Paralyzed,
            });
        }
    }
    block
}

fn recovers(pokemon: Id, condition: ConditionKind) -> ChangeKind {
    ChangeKind::Condition {
        pokemon,
        add: None,
        remove: Some(condition),
    }
}

/// Whether the attached Energy pays the player's Active's Retreat Cost as it is now (after
/// every effect that changes it): what the turn's retreat needs, by the rulebook.
pub(super) fn retreat_cost_paid(s: &Session, player: Player) -> bool {
    s.state.players[player as usize].active.is_some() && !matches!(retreat_ways(s, player), RetreatWays::None)
}

/// How many Energy the Active's attached Energy is short of its Retreat Cost: 0 when it pays
/// it (`retreat_cost_paid`), else the cost less the units attached (at least 1); none with no
/// Active.
pub(super) fn retreat_short(s: &Session, player: Player) -> Option<u32> {
    s.state.players[player as usize].active.as_ref()?;
    if retreat_cost_paid(s, player) {
        return Some(0);
    }
    let cost = super::continuous::retreat_cost(s, player);
    let units: u32 = attached_units(s, player)
        .iter()
        .map(|(_, u)| u.len() as u32)
        .sum();
    Some(cost.saturating_sub(units).max(1))
}

/// How the Active's Retreat Cost can be paid (`docs/engine.md`, "Provides"): by discarding a
/// **minimal** set of attached Energy cards whose units add up to at least the cost (no card
/// could be left out and still cover it).
enum RetreatWays {
    /// The attached Energy can't cover it.
    None,
    /// One way (or a cost of 0, nothing): no choice.
    One(Vec<Id>),
    /// A `RetreatCost` choice.
    Choice(Choice),
}

fn retreat_ways(s: &Session, player: Player) -> RetreatWays {
    let cost = super::continuous::retreat_cost(s, player);
    if cost == 0 {
        return RetreatWays::One(Vec::new());
    }
    let energy = attached_units(s, player);
    let choice = |options: Vec<Pick>, min: u32, max: u32, only: Vec<Vec<Pick>>| {
        RetreatWays::Choice(Choice {
            player,
            kind: ChoiceKind::RetreatCost,
            options,
            min,
            max,
            only,
        })
    };
    // Every card one unit: the minimal sets are every choice of `cost` cards.
    if energy.iter().all(|(_, units)| units.len() == 1) {
        let ids: Vec<Id> = energy.into_iter().map(|(id, _)| id).collect();
        return match (ids.len() as u32).cmp(&cost) {
            Ordering::Less => RetreatWays::None,
            Ordering::Equal => RetreatWays::One(ids),
            Ordering::Greater => choice(ids.into_iter().map(Pick::Card).collect(), cost, cost, Vec::new()),
        };
    }
    let mut sets: Vec<Vec<Id>> = Vec::new();
    for mask in 1u64..(1 << energy.len()) {
        let set: Vec<(Id, u32)> = energy
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, (id, units))| (*id, units.len() as u32))
            .collect();
        let total: u32 = set.iter().map(|(_, n)| n).sum();
        if total >= cost && set.iter().all(|(_, n)| total - n < cost) {
            sets.push(set.into_iter().map(|(id, _)| id).collect());
        }
    }
    sets.sort_by_key(Vec::len);
    match sets.len() {
        0 => RetreatWays::None,
        1 => RetreatWays::One(sets.pop().expect("one")),
        _ => {
            let options = energy
                .iter()
                .map(|(id, _)| *id)
                .filter(|id| sets.iter().any(|set| set.contains(id)))
                .map(Pick::Card)
                .collect();
            let (min, max) = (sets[0].len() as u32, sets[sets.len() - 1].len() as u32);
            let only = sets
                .into_iter()
                .map(|set| set.into_iter().map(Pick::Card).collect())
                .collect();
            choice(options, min, max, only)
        }
    }
}

/// The step that runs a checked command.
pub(super) fn step(player: Player, command: Command) -> Step {
    match command {
        Command::PlayBasic { card } => Step::PlayBasic { player, card },
        Command::AttachEnergy { card, onto } => Step::AttachEnergy { player, card, onto },
        Command::Evolve { card, onto } => Step::Evolve { player, card, onto },
        Command::Retreat { to } => Step::Retreat { player, to },
        Command::Attack { attack } => Step::Attack { player, attack },
        Command::EndTurn => Step::EndTurn { player },
        Command::PlaceStart { .. } => unreachable!("a setup command"),
        Command::PlayCard { .. } | Command::UseAbility { .. } | Command::UseStadium => {
            unreachable!("a card effect runs its card's steps")
        }
    }
}
