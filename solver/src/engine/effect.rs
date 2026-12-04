//! Card effects as engine steps (`docs/engine.md`, "Effect kinds", one-shot): what the
//! card files' DSL (`crate::cards::dsl`) builds, and how each step runs.
//!
//! Playing an Item or Supporter: `playCard`, the card moves to pending, its script's costs
//! and steps run (pausing at choices and chance), then it moves to the discard pile and the
//! action ends. A Supporter is one per turn, and not on the first player's turn 1.
//!
//! Using an activated Ability: `useAbility` names the Pokémon, and its script's steps run.

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, Ability, CardEffect, PokemonEffect, Script};
use crate::game::action::{ActionKind, ChangeKind, Coin, ConditionKind, DeckPos, NewCard, Seen, Zone};
use crate::game::queries::{
    abilities_used_this_turn, ability_uses_this_turn, bench_limit, has_seen_deck, prizes_remaining,
    stadium_played_this_turn, supporter_played_this_turn, tool_limit, unseen,
};
use crate::game::record::Contents;
use crate::game::{Id, Player};

use super::setup::{at, cards as cards_step};
use super::turn::can_evolve_now;
use super::{
    Chance, ChanceKind, Choice, ChoiceKind, EngineError, Input, Outcome, Pause, Pick, Reason, Session, Step,
    UnknownDeck,
};

/// One step of a card's effect: plain data.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// The player discards `count` cards that pass `filter`, of their choice, from `from`
    /// (only the hand so far).
    Discard {
        from: Zone,
        count: u32,
        filter: Filter,
    },
    /// The player looks through `from` (only the deck so far) for cards that pass `filter`
    /// and puts the ones they choose into `to` (the hand, or the Bench up to its limit).
    Search {
        from: Zone,
        filter: Filter,
        count: Count,
        to: Zone,
        /// Both players see the cards found.
        reveal: bool,
    },
    ShuffleDeck,
    /// The Active of `whose` side switches with 1 of that side's Benched Pokémon, of the
    /// player's choice (Switch: yours; Boss's Orders: your opponent's).
    SwitchActive {
        whose: Whose,
    },
    /// The player's hand into their deck, then a shuffle; each player's in turn when
    /// `each_player` (Judge).
    ShuffleHandIntoDeck {
        each_player: bool,
    },
    /// The player chooses 1 of their Basic Pokémon in play and evolves it with a Stage 2
    /// from their hand that evolves from it, skipping the Stage 1 (Rare Candy).
    EvolveSkippingStage1,
    /// The player draws `count` cards, or the instead count while its condition holds (as
    /// many as the deck has, if fewer); then their opponent draws as many when `each_player`
    /// (Judge).
    Draw {
        count: u32,
        instead: Option<(Condition, u32)>,
        each_player: bool,
    },
    /// `then` runs only if `condition` holds when its turn comes.
    When {
        condition: Condition,
        then: Box<Effect>,
    },
    /// Every card of the Pokémon using the effect (its stack and attached cards) into the
    /// deck, then a shuffle (Dudunsparce's Run Away Draw).
    ShuffleThisPokemonIntoDeck,
    /// The Active Pokémon of `whose` side is now affected by a Special Condition (Asleep,
    /// Confused and Paralyzed replace each other; Poisoned and Burned stack with them).
    SpecialCondition {
        whose: Whose,
        condition: ConditionKind,
    },
    /// "Flip a coin. If heads, …": a chance, rolled or called; `heads` runs on heads.
    FlipCoin {
        heads: Option<Box<Effect>>,
    },
    /// The player draws until they have `hand_size` cards in their hand (as many as the deck
    /// has, if fewer). The card being played isn't in the hand.
    DrawUntil {
        hand_size: u32,
    },
    /// "During this turn, your Pokémon's attacks do `amount` more damage to your opponent's
    /// Active Pokémon": nothing happens as it runs; an attack's damage reads it from this
    /// turn's actions (`more_damage_this_turn`).
    MoreDamageThisTurn {
        amount: u32,
    },
    /// Test-only (M6 35): does nothing, standing in for a kind of effect the solver's rules
    /// haven't classified. No real card file uses it (the fast guard).
    Unclassified,
}

/// Whose Pokémon a step acts on, from the side of the player whose card it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Yours,
    Opponents,
}

impl Whose {
    fn of(self, player: Player) -> Player {
        match self {
            Whose::Yours => player,
            Whose::Opponents => 1 - player,
        }
    }
}

/// Something about the table a step's text depends on, checked as the step runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    /// The player has exactly this many Prize cards remaining.
    PrizesRemaining(u32),
    /// An earlier step of this effect drew a card ("If you drew any cards in this way").
    DrewCards,
    /// The player has a Pokémon with this name in play ("if you have Solrock in play").
    InPlayNamed(&'static str),
}

impl Condition {
    fn holds(self, s: &Session, player: Player) -> bool {
        match self {
            Condition::PrizesRemaining(n) => prizes_remaining(&s.state, player) == n,
            Condition::DrewCards => s.building.as_ref().is_some_and(|b| {
                b.action.changes.iter().any(
                    |c| matches!(&c.kind, ChangeKind::Draw { player: p, cards } if *p == player && !cards.is_empty()),
                )
            }),
            Condition::InPlayNamed(name) => {
                let me = &s.state.players[player as usize];
                me.active
                    .iter()
                    .chain(&me.bench)
                    .any(|pk| pk.stack.last().and_then(|&id| s.card(id)).is_some_and(|c| c.name == name))
            }
        }
    }

    /// Whether what both players can see shows the condition can't hold when its step runs.
    fn cannot_hold(self, s: &Session, player: Player) -> bool {
        match self {
            Condition::PrizesRemaining(_) => false,
            Condition::DrewCards => s.state.players[player as usize].deck.size() == 0,
            // The table is public, but a step before this one may change it.
            Condition::InPlayNamed(_) => false,
        }
    }
}

/// What a card must be: every property holds, or the `or` filter passes ("a Pokémon or a
/// Basic Energy card").
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub all: Vec<Property>,
    pub or: Option<Box<Filter>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Pokemon,
    /// A Basic card's stage (with `Pokemon`: a Basic Pokémon).
    Basic,
    /// Printed HP at most this.
    HpAtMost(u32),
    /// No Rule Box (Pokémon ex, Mega Evolution Pokémon ex).
    NoRuleBox,
    /// A Supporter card.
    Supporter,
    /// A Basic Energy card.
    BasicEnergy,
    /// Of this type: a Pokémon of it, or an Energy that provides it ("Basic Fighting
    /// Energy", "Basic Fighting Pokémon").
    OfType(Type),
}

/// A Pokémon or Energy type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Grass,
    Fire,
    Water,
    Lightning,
    Psychic,
    Fighting,
    Darkness,
    Metal,
    Dragon,
    Colorless,
}

impl Type {
    /// As `cards.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            Type::Grass => "Grass",
            Type::Fire => "Fire",
            Type::Water => "Water",
            Type::Lightning => "Lightning",
            Type::Psychic => "Psychic",
            Type::Fighting => "Fighting",
            Type::Darkness => "Darkness",
            Type::Metal => "Metal",
            Type::Dragon => "Dragon",
            Type::Colorless => "Colorless",
        }
    }
}

/// How many cards a step takes: between `min` and `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    pub min: u32,
    pub max: u32,
}

impl Filter {
    /// Every card passes ("discard 2 other cards").
    pub fn any() -> Filter {
        Filter {
            all: Vec::new(),
            or: None,
        }
    }

    pub fn is_any(&self) -> bool {
        self.all.is_empty() && self.or.is_none()
    }

    pub fn passes(&self, card: &Card) -> bool {
        self.all.iter().all(|p| match p {
            Property::Pokemon => card.kind == Kind::Pokemon,
            Property::Basic => card.stage.as_deref() == Some("Basic"),
            Property::HpAtMost(hp) => card.hp.is_some_and(|h| h <= *hp),
            Property::NoRuleBox => card.rule_box().is_none(),
            Property::Supporter => card.is_supporter(),
            Property::BasicEnergy => card.kind == Kind::Energy && card.basic,
            Property::OfType(t) => match card.kind {
                Kind::Pokemon => card.types.iter().any(|name| name == t.name()),
                Kind::Energy => card.provides.as_deref() == Some(t.name()),
                _ => false,
            },
        }) || self.or.as_ref().is_some_and(|f| f.passes(card))
    }
}

/// The effect of a card from the hand, if it has a card file.
fn effect(s: &Session, card: Id) -> Option<&'static CardEffect> {
    let data = s.card(card)?;
    Some(&cards::of(&data.id)?.effect)
}

/// An Item's or Supporter's script: its card file's, or none (blank) for one without a card
/// file (`docs/engine.md`, "Unsupported cards").
fn script(s: &Session, card: Id) -> &'static Script {
    static BLANK: Script = Script {
        conditions: Vec::new(),
        costs: Vec::new(),
        steps: Vec::new(),
    };
    effect(s, card).and_then(CardEffect::script).unwrap_or(&BLANK)
}

/// Whether the player can play this Trainer now. Reads only what the player can see.
pub(super) fn check_play(s: &Session, player: Player, card: Id) -> Result<(), Reason> {
    let me = &s.state.players[player as usize];
    if !me.hand.contains(&card) {
        return Err(Reason::NotInHand);
    }
    let Some(data) = s.card(card).filter(|c| c.kind == Kind::Trainer) else {
        return Err(Reason::NotATrainer);
    };
    if data.is_stadium() {
        return check_stadium(s, player, data);
    }
    if data.is_tool() {
        if tool_targets(s, player).is_empty() {
            return Err(Reason::NoRoomForTool);
        }
        return Ok(());
    }
    if data.is_supporter() {
        // Global turn 1 is the first player's first turn.
        if s.state.turn == 1 {
            return Err(Reason::FirstTurnGoingFirst);
        }
        if supporter_played_this_turn(&s.state, s.cards, player) {
            return Err(Reason::SupporterAlreadyPlayed);
        }
    }
    check_script(s, player, card, script(s, card))
}

/// A Stadium (none has an effect yet): one per turn, and not while a Stadium with the same
/// name is in play.
fn check_stadium(s: &Session, player: Player, card: &Card) -> Result<(), Reason> {
    if stadium_played_this_turn(&s.state, s.cards, player) {
        return Err(Reason::StadiumAlreadyPlayed);
    }
    if s.state
        .stadium
        .iter()
        .any(|&id| s.card(id).is_some_and(|c| c.name == card.name))
    {
        return Err(Reason::SameStadiumInPlay);
    }
    Ok(())
}

/// The player's Pokémon in play (by bottom card) with room for another Tool (none has an
/// effect yet), the Active first.
fn tool_targets(s: &Session, player: Player) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| {
            let tools = pk
                .attached
                .iter()
                .filter(|&&id| s.card(id).is_some_and(Card::is_tool))
                .count();
            tools < tool_limit(&s.state, pk.stack[0])
        })
        .map(|pk| pk.stack[0])
        .collect()
}

/// The Ability of the player's Pokémon that `pokemon` is part of (its top card's), if it has
/// a card file.
pub(super) fn ability(s: &Session, player: Player, pokemon: Id) -> Result<&'static Ability, Reason> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&pokemon))
        .ok_or(Reason::NotInPlay)?;
    let top = pk
        .stack
        .last()
        .and_then(|&id| s.card(id))
        .ok_or(Reason::NoAbility)?;
    if top.abilities.is_empty() {
        return Err(Reason::NoAbility);
    }
    match cards::of(&top.id).map(|def| &def.effect) {
        Some(CardEffect::Pokemon(PokemonEffect {
            ability: Some(ability),
            ..
        })) => Ok(ability),
        _ => Err(Reason::AbilityUnsupported),
    }
}

/// Whether the player can use the Ability of their Pokémon that `pokemon` is part of now.
/// Reads only what the player can see.
pub(super) fn check_ability(s: &Session, player: Player, pokemon: Id) -> Result<(), Reason> {
    let ability = ability(s, player, pokemon)?;
    if ability.trigger.is_some() {
        return Err(Reason::TriggeredAbility);
    }
    check_use(s, player, pokemon, ability)
}

/// Whether the player's Pokémon that `pokemon` is part of can use its Ability now, whether
/// by a command or as it fires: its limits, then its script's conditions.
pub(super) fn check_use(s: &Session, player: Player, pokemon: Id, ability: &Ability) -> Result<(), Reason> {
    let bottom = super::turn::bottom(s, player, pokemon);
    if ability.once_per_turn && abilities_used_this_turn(&s.state).contains(&bottom) {
        return Err(Reason::AbilityAlreadyUsed);
    }
    if let Some(part) = ability.one_per_turn_named
        && used_ability_named(s, player, part)
    {
        return Err(Reason::NamedAbilityUsed);
    }
    check_script(s, player, bottom, &ability.script)
}

/// Whether the player used an Ability with `part` in its name this turn (the card that used
/// it, even if it evolved or left play since).
fn used_ability_named(s: &Session, player: Player, part: &str) -> bool {
    ability_uses_this_turn(&s.state)
        .into_iter()
        .filter(|&(who, _)| who == player)
        .filter_map(|(_, user)| s.card(user))
        .any(|c| c.abilities.iter().any(|a| a.name.contains(part)))
}

/// A script's costs and conditions, and whether it would do anything. `source` is the
/// played card (pending, so not one of the hand's "other" cards) or the Pokémon using it.
fn check_script(s: &Session, player: Player, source: Id, script: &Script) -> Result<(), Reason> {
    if !script.conditions.iter().all(|c| c.holds(s, player)) {
        return Err(Reason::ConditionNotMet);
    }
    for cost in &script.costs {
        if !can_pay(s, player, source, cost) {
            return Err(Reason::ConditionNotMet);
        }
    }
    if !script.steps.iter().all(|e| condition_met(s, player, e)) {
        return Err(Reason::ConditionNotMet);
    }
    if !script.steps.is_empty() && script.steps.iter().all(|e| does_nothing(s, player, source, e)) {
        return Err(Reason::WouldHaveNoEffect);
    }
    Ok(())
}

/// Whether the conditions a step's text sets for playing the card hold (Rare Candy: a Basic
/// that can evolve now, and a Stage 2 in hand for it).
fn condition_met(s: &Session, player: Player, effect: &Effect) -> bool {
    match effect {
        Effect::EvolveSkippingStage1 => !stage_2_targets(s, player).is_empty(),
        _ => true,
    }
}

/// Rare Candy's targets: each of the player's Basic Pokémon in play (by its bottom card) that
/// can evolve now, with the Stage 2 cards in the hand that evolve from it, one per print.
fn stage_2_targets(s: &Session, player: Player) -> Vec<(Id, Vec<Id>)> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter_map(|pk| {
            let basic = s.card(*pk.stack.last()?)?;
            if basic.stage.as_deref() != Some("Basic") || can_evolve_now(s, pk.stack[0]).is_err() {
                return None;
            }
            let mut stage_2s: Vec<Id> = Vec::new();
            for &id in &me.hand {
                let print = s.state.print_of(id);
                let new_print = stage_2s.iter().all(|&other| s.state.print_of(other) != print);
                if new_print && s.card(id).is_some_and(|c| skips_stage_1(s.cards, c, &basic.name)) {
                    stage_2s.push(id);
                }
            }
            (!stage_2s.is_empty()).then_some((pk.stack[0], stage_2s))
        })
        .collect()
}

/// Whether `card` is a Stage 2 that evolves from a Stage 1 that evolves from `basic` (by
/// name).
fn skips_stage_1(cards: &Cards, card: &Card, basic: &str) -> bool {
    card.stage.as_deref() == Some("Stage 2")
        && card.evolves_from.as_deref().is_some_and(|stage_1| {
            cards
                .named(stage_1)
                .iter()
                .any(|c| c.stage.as_deref() == Some("Stage 1") && c.evolves_from.as_deref() == Some(basic))
        })
}

/// Whether what both players can see shows the step would do nothing (owner ruling,
/// `docs/engine.md`, "Playing a card whose effect would do nothing"). Never reads the deck's
/// contents or the prizes: a search of a deck that still has cards might find something.
fn does_nothing(s: &Session, player: Player, card: Id, effect: &Effect) -> bool {
    let me = &s.state.players[player as usize];
    match effect {
        Effect::Discard { .. } => !can_pay(s, player, card, effect),
        Effect::Search {
            from: Zone::Discard,
            filter,
            to,
            ..
        } => discard_found(s, player, filter).is_empty() || room(s, player, *to) == 0,
        Effect::Search { to, .. } => me.deck.size() == 0 || room(s, player, *to) == 0,
        // "Then, shuffle your deck" only follows a search: on its own it isn't an effect.
        Effect::ShuffleDeck => true,
        Effect::SwitchActive { whose } => {
            let side = &s.state.players[whose.of(player) as usize];
            side.active.is_none() || side.bench.is_empty()
        }
        // Lillie's Determination: nothing to shuffle in and nothing to draw (owner, 2026-11-28).
        // Judge: nor in the opponent's hand or deck.
        Effect::ShuffleHandIntoDeck { each_player } => {
            me.hand.iter().all(|&id| id == card)
                && (!each_player
                    || s.state.players[Whose::Opponents.of(player) as usize]
                        .hand
                        .is_empty())
        }
        Effect::Draw { each_player, .. } => {
            me.deck.size() == 0
                && (!each_player || s.state.players[Whose::Opponents.of(player) as usize].deck.size() == 0)
        }
        // Its condition already asks for a Basic to evolve and a Stage 2 to do it with.
        Effect::EvolveSkippingStage1 => false,
        Effect::When { condition, then } => {
            condition.cannot_hold(s, player) || does_nothing(s, player, card, then)
        }
        Effect::ShuffleThisPokemonIntoDeck => false,
        Effect::SpecialCondition { whose, .. } => s.state.players[whose.of(player) as usize].active.is_none(),
        Effect::FlipCoin { .. } => false,
        Effect::DrawUntil { hand_size } => {
            let others = me.hand.iter().filter(|&&id| id != card).count() as u32;
            me.deck.size() == 0 || others >= *hand_size
        }
        Effect::MoreDamageThisTurn { .. } | Effect::Unclassified => false,
    }
}

fn can_pay(s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
    match cost {
        Effect::Discard {
            from: Zone::Hand,
            count,
            filter,
        } => {
            let others = s.state.players[player as usize]
                .hand
                .iter()
                .filter(|&&id| id != card && s.card(id).is_some_and(|c| filter.passes(c)))
                .count();
            others as u32 >= *count
        }
        _ => false,
    }
}

/// The steps of a checked `PlayCard`.
pub(super) fn play_steps(s: &Session, player: Player, card: Id) -> Vec<Step> {
    if s.card(card).is_some_and(Card::is_stadium) {
        return vec![Step::PlayStadium { player, card }];
    }
    if s.card(card).is_some_and(Card::is_tool) {
        return vec![Step::PlayTool { player, card }];
    }
    let script = script(s, card);
    let mut steps = vec![Step::PlayTrainer { player, card }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::TrainerDone { player, card });
    steps
}

/// The steps of a checked `UseAbility`.
pub(super) fn ability_steps(s: &Session, player: Player, pokemon: Id) -> Vec<Step> {
    let script = &ability(s, player, pokemon).expect("checked").script;
    let pokemon = super::turn::bottom(s, player, pokemon);
    let mut steps = vec![Step::UseAbility { player, pokemon }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::Finish);
    steps
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::PlayTrainer { player, card } => {
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Pending),
            })?;
            Ok(None)
        }
        Step::PlayStadium { player, card } => {
            let old = s.state.stadium.clone();
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Stadium),
            })?;
            // The Stadium it replaces goes to its owner's discard pile.
            if !old.is_empty() {
                s.change(ChangeKind::Move {
                    cards: old,
                    to: at(Zone::Discard),
                })?;
            }
            s.finish()?;
            Ok(None)
        }
        Step::PlayTool { player, card } => {
            let targets = tool_targets(s, player);
            if let [onto] = targets[..] {
                attach_tool(s, player, card, onto)?;
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::UseAbility { player, pokemon } => {
            s.begin(ActionKind::UseAbility { player, pokemon })?;
            Ok(None)
        }
        Step::TrainerDone { card, .. } => {
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Discard),
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::Effect { player, ref effect } => match effect.clone() {
            Effect::Discard {
                from: Zone::Hand,
                count,
                ref filter,
            } => {
                let hand: Vec<Id> = s.state.players[player as usize]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&id| s.card(id).is_some_and(|c| filter.passes(c)))
                    .collect();
                // A cost is checked before (`can_pay`); an attack's discard takes what it can.
                if hand.len() as u32 <= count {
                    if !hand.is_empty() {
                        discard(s, hand)?;
                    }
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Discard,
                    options: hand.into_iter().map(Pick::Card).collect(),
                    min: count,
                    max: count,
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Search { from: Zone::Deck, .. } => {
                let deck = &s.state.players[player as usize].deck;
                if let Some(pool) = deck.contents.clone() {
                    return look_at_deck(s, player, effect.clone(), Some(pool.clone()), pool);
                }
                let count = deck.count;
                let Some(unseen) = unseen_cards(s, player) else {
                    return Err(EngineError::Unsupported(
                        "a search of a deck the session doesn't know",
                    ));
                };
                let outside = unseen.iter().map(|(_, n)| n).sum::<u32>() - count;
                if outside == 0 {
                    return look_at_deck(s, player, effect.clone(), Some(unseen.clone()), unseen);
                }
                // The player has seen their deck, but the record doesn't hold it (a Live log
                // that didn't list a search): assume the unknown cards outside it aren't the
                // ones searched for (owner, 2026-11-29). Before the first search the chance stays: the solver needs it.
                if has_seen_deck(&s.state, player, s.state.turn) {
                    return look_at_deck(s, player, effect.clone(), None, unseen);
                }
                // Cards seen going back into the deck can't be prizes: the prizes' weights
                // say how likely each split is. (Not seen yet also holds the prizes a Live
                // import fills in, which the record knows and `unseen` leaves out; the solver
                // deals them face down, `game::as_they_knew_it`.)
                let weights = match s.own_deck_now(player)? {
                    Some((_, weights)) if !weights.0.is_empty() => Some(weights),
                    _ => None,
                };
                let chance = Chance {
                    kind: ChanceKind::Prizes {
                        player,
                        count: outside,
                    },
                    pool: unseen,
                    unknown: weights.map(|weights| UnknownDeck {
                        prizes: outside,
                        weights,
                    }),
                };
                s.wait(step, Pause::Chance(chance))
            }
            Effect::Search {
                from: Zone::Discard,
                ref filter,
                count,
                to: to @ Zone::Hand,
                ..
            } => {
                // The discard pile is public: its cards have ids, so the options are cards.
                let found = discard_found(s, player, filter);
                let max = count.max.min(found.len() as u32).min(room(s, player, to));
                let min = count.min.min(max);
                if max == 0 {
                    return Ok(None);
                }
                if found.len() as u32 == min {
                    s.change(ChangeKind::Move {
                        cards: found,
                        to: at(to),
                    })?;
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Search,
                    options: found.into_iter().map(Pick::Card).collect(),
                    min,
                    max,
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ShuffleDeck => {
                s.change(ChangeKind::Shuffle { player })?;
                Ok(None)
            }
            Effect::SwitchActive { whose } => {
                let side = whose.of(player);
                let bench: Vec<Id> = s.state.players[side as usize]
                    .bench
                    .iter()
                    .map(|pk| pk.stack[0])
                    .collect();
                // A card's switch is checked before (`does_nothing`); an attack's switch with
                // an empty Bench does nothing.
                if bench.is_empty() {
                    return Ok(None);
                }
                if let [only] = bench[..] {
                    s.change(ChangeKind::Switch {
                        player: side,
                        bench: only,
                    })?;
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: match whose {
                        Whose::Yours => ChoiceKind::Benched,
                        Whose::Opponents => ChoiceKind::OpponentsBenched,
                    },
                    options: bench.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ShuffleHandIntoDeck { each_player } => {
                let players = if each_player {
                    vec![player, Whose::Opponents.of(player)]
                } else {
                    vec![player]
                };
                for p in players {
                    let hand = s.state.players[p as usize].hand.clone();
                    if !hand.is_empty() {
                        s.change(ChangeKind::ToDeck {
                            cards: hand,
                            pos: DeckPos::Pool,
                        })?;
                    }
                    s.change(ChangeKind::Shuffle { player: p })?;
                }
                Ok(None)
            }
            Effect::Draw {
                count,
                instead,
                each_player,
            } => {
                let count = match instead {
                    Some((condition, n)) if condition.holds(s, player) => n,
                    _ => count,
                };
                // Queued at the front: the opponent's draw first, so it comes after yours.
                if each_player {
                    let them = Whose::Opponents.of(player);
                    let theirs = count.min(s.state.players[them as usize].deck.size());
                    if theirs > 0 {
                        s.queue.push_front(cards_step(them, theirs, Zone::Hand));
                    }
                }
                let count = count.min(s.state.players[player as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(player, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::DrawUntil { hand_size } => {
                let me = &s.state.players[player as usize];
                let count = hand_size.saturating_sub(me.hand.len() as u32).min(me.deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(player, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::MoreDamageThisTurn { .. } | Effect::Unclassified => Ok(None),
            Effect::EvolveSkippingStage1 => {
                let basics: Vec<Id> = stage_2_targets(s, player)
                    .into_iter()
                    .map(|(onto, _)| onto)
                    .collect();
                if let [onto] = basics[..] {
                    s.queue.push_front(Step::Stage2Onto { player, onto });
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: basics.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::When { condition, then } => {
                if condition.holds(s, player) {
                    s.queue.push_front(Step::Effect {
                        player,
                        effect: *then,
                    });
                }
                Ok(None)
            }
            Effect::ShuffleThisPokemonIntoDeck => {
                let Some(ActionKind::UseAbility { pokemon, .. }) =
                    s.building.as_ref().map(|b| &b.action.kind)
                else {
                    return Err(EngineError::Unsupported("\"this Pokémon\" outside an Ability"));
                };
                let me = &s.state.players[player as usize];
                let pk = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .find(|pk| pk.stack.contains(pokemon))
                    .expect("the Pokémon using its Ability is in play");
                let cards = pk.stack.iter().chain(&pk.attached).copied().collect();
                s.change(ChangeKind::ToDeck {
                    cards,
                    pos: DeckPos::Pool,
                })?;
                s.change(ChangeKind::Shuffle { player })?;
                Ok(None)
            }
            Effect::SpecialCondition { whose, condition } => {
                if let Some(pk) = &s.state.players[whose.of(player) as usize].active {
                    let pokemon = pk.stack[0];
                    s.change(ChangeKind::Condition {
                        pokemon,
                        add: Some(condition),
                        remove: None,
                    })?;
                }
                Ok(None)
            }
            Effect::FlipCoin { .. } => {
                let chance = Chance {
                    kind: ChanceKind::CoinFlip,
                    pool: Vec::new(),
                    unknown: None,
                };
                s.wait(step, Pause::Chance(chance))
            }
            effect => Err(EngineError::Unsupported(unsupported(&effect))),
        },
        Step::SearchFound {
            player,
            effect:
                Effect::Search {
                    ref filter,
                    count,
                    to,
                    ..
                },
            ref pool,
        } => {
            let found: Vec<Pick> = pool
                .iter()
                .filter(|(print, _)| s.cards.of_print(print).is_some_and(|c| filter.passes(c)))
                .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.clone()), *n as usize))
                .collect();
            let max = count.max.min(found.len() as u32).min(room(s, player, to));
            if max == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Search,
                min: count.min.min(max),
                max,
                options: found,
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::Stage2Onto { player, onto } => {
            let stage_2s = stage_2_targets(s, player)
                .into_iter()
                .find(|(basic, _)| *basic == onto)
                .map(|(_, cards)| cards)
                .expect("checked");
            if let [only] = stage_2s[..] {
                return evolve(s, only, onto).map(|()| None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Evolution,
                options: stage_2s.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
            };
            s.wait(step, Pause::Choice(choice))
        }
        step => unreachable!("{step:?} isn't an effect step"),
    }
}

/// The player looks at their deck (`contents` when the session knows them), and the search
/// finds among `pool`.
fn look_at_deck(
    s: &mut Session,
    player: Player,
    effect: Effect,
    contents: Option<Contents>,
    pool: Contents,
) -> Result<Option<Pause>, EngineError> {
    s.change(ChangeKind::LookAtDeck { player, contents })?;
    s.queue.push_front(Step::SearchFound { player, effect, pool });
    Ok(None)
}

/// The player's unseen cards (`queries::unseen`), when the session knows their deck at the
/// start.
fn unseen_cards(s: &Session, player: Player) -> Option<Contents> {
    let deck = s.record.start.players[player as usize].deck.contents.as_ref()?;
    Some(unseen(&s.state, deck, player))
}

/// The cards in the player's discard pile that pass `filter`, in pile order.
fn discard_found(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    s.state.players[player as usize]
        .discard
        .iter()
        .copied()
        .filter(|&id| s.card(id).is_some_and(|c| filter.passes(c)))
        .collect()
}

/// How many cards `to` can take: the free Bench spaces, or any number.
fn room(s: &Session, player: Player, to: Zone) -> u32 {
    match to {
        Zone::Bench => {
            let bench = s.state.players[player as usize].bench.len();
            bench_limit(&s.state, player).saturating_sub(bench) as u32
        }
        _ => u32::MAX,
    }
}

fn unsupported(effect: &Effect) -> &'static str {
    match effect {
        Effect::Discard { .. } => "a discard from anywhere but the hand",
        Effect::Search { .. } => {
            "a search of anything but the deck, or of the discard pile into anywhere but the hand"
        }
        Effect::ShuffleDeck => "shuffling the deck",
        Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::EvolveSkippingStage1
        | Effect::When { .. }
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::SpecialCondition { .. }
        | Effect::FlipCoin { .. }
        | Effect::DrawUntil { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Unclassified => {
            unreachable!("always supported")
        }
    }
}

/// A paused effect step, given the player's choice or the chance's outcome.
/// A Tool played from the hand onto one of the player's Pokémon: one `playCard` action.
fn attach_tool(s: &mut Session, player: Player, card: Id, onto: Id) -> Result<(), EngineError> {
    s.begin(ActionKind::PlayCard { player, card })?;
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Attached { on: onto }),
    })?;
    s.finish()
}

pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    let picks = match (&step, input) {
        (
            Step::Effect {
                player,
                effect: Effect::FlipCoin { heads },
            },
            Input::Outcome(Outcome::Coin(result)),
        ) => {
            s.change(ChangeKind::CoinFlip { result })?;
            if let (Coin::Heads, Some(heads)) = (result, heads) {
                s.queue.push_front(Step::Effect {
                    player: *player,
                    effect: (**heads).clone(),
                });
            }
            return Ok(());
        }
        // A deck search's Prizes chance (a discard pile search asks only a choice).
        (
            Step::Effect {
                player,
                effect: effect @ Effect::Search { from: Zone::Deck, .. },
            },
            input,
        ) => {
            let unseen = unseen_cards(s, *player).expect("a Prizes chance has unseen cards");
            return match input {
                // The deck is the unseen cards less those outside it.
                Input::Outcome(Outcome::Cards(outside)) => {
                    let mut deck = unseen;
                    for print in &outside {
                        let entry = deck
                            .iter_mut()
                            .find(|(p, n)| p == print && *n > 0)
                            .expect("checked");
                        entry.1 -= 1;
                    }
                    deck.retain(|(_, n)| *n > 0);
                    look_at_deck(s, *player, effect.clone(), Some(deck.clone()), deck)
                }
                input => unreachable!("a search got {input:?}"),
            }
            .map(|_| ());
        }
        (_, Input::Picks(picks)) => picks,
        (step, _) => unreachable!("{step:?} got an outcome it didn't ask for"),
    };
    let (player, effect) = match step {
        Step::Effect { player, effect } | Step::SearchFound { player, effect, .. } => (player, effect),
        Step::Stage2Onto { onto, .. } => {
            let card = card_pick(picks.into_iter().next().expect("min 1"));
            return evolve(s, card, onto);
        }
        Step::PlayTool { player, card } => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            return attach_tool(s, player, card, onto);
        }
        step => unreachable!("{step:?} doesn't wait for a choice"),
    };
    match effect {
        Effect::Discard { .. } => {
            let cards = picks.into_iter().map(card_pick).collect();
            discard(s, cards)
        }
        Effect::Search {
            from: Zone::Discard,
            to,
            ..
        } => {
            let cards = picks.into_iter().map(card_pick).collect();
            s.change(ChangeKind::Move { cards, to: at(to) })
        }
        Effect::Search { to, reveal, .. } => {
            if picks.is_empty() {
                return Ok(());
            }
            let cards = picks
                .into_iter()
                .map(|p| match p {
                    Pick::Print(print) => NewCard {
                        id: s.new_id(),
                        card: Some(print),
                    },
                    p => unreachable!("{p:?} isn't a card in the deck"),
                })
                .collect();
            s.change(ChangeKind::FromDeck {
                player,
                cards,
                to: at(to),
                seen: reveal.then_some(Seen::All),
            })
        }
        Effect::SwitchActive { whose } => {
            let bench = card_pick(picks.into_iter().next().expect("min 1"));
            s.change(ChangeKind::Switch {
                player: whose.of(player),
                bench,
            })
        }
        Effect::EvolveSkippingStage1 => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            s.queue.push_front(Step::Stage2Onto { player, onto });
            Ok(())
        }
        Effect::ShuffleDeck
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::When { .. }
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::SpecialCondition { .. }
        | Effect::FlipCoin { .. }
        | Effect::DrawUntil { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Unclassified => {
            unreachable!("this step has no choice")
        }
    }
}

fn card_pick(pick: Pick) -> Id {
    match pick {
        Pick::Card(id) => id,
        p => unreachable!("{p:?} isn't a card"),
    }
}

/// `card` from the hand onto the stack of the Pokémon whose bottom card is `onto`.
fn evolve(s: &mut Session, card: Id, onto: Id) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Stack { on: onto }),
    })
}

fn discard(s: &mut Session, cards: Vec<Id>) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Discard),
    })
}
