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
use crate::game::fold::with_known_cards;
use crate::game::queries::{
    abilities_used_this_turn, ability_uses_this_turn, bench_limit, has_seen_deck, prizes_remaining,
    stadium_played_this_turn, stadium_used_this_turn, supporter_played_this_turn, tool_limit, unseen,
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
        count: Count,
        filter: Filter,
    },
    /// The player looks through `from` (the deck, or the discard pile) for cards that pass
    /// `filter` and puts the ones they choose into `to` (from the deck: the hand, or the Bench
    /// up to its limit; from the discard pile: the hand, or the deck's pool).
    Search {
        from: Zone,
        filter: Filter,
        count: Count,
        to: Zone,
        /// Both players see the cards found.
        reveal: bool,
    },
    ShuffleDeck,
    /// The Active of `whose` side switches with 1 of that side's Benched Pokémon whose top
    /// card passes `filter`, of the player's choice (Switch: yours; Boss's Orders: your
    /// opponent's; Subjugating Chains: a Benched Darkness Pokémon except any Pecharunt ex),
    /// while that side's Active's top card passes `active` (Surfing Beach: "their Active Water
    /// Pokémon").
    SwitchActive {
        whose: Whose,
        filter: Filter,
        active: Filter,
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
    /// A lasting "can't" effect of an attack (`lockout::Lockout`): nothing happens as it
    /// runs; the Lockouts query reads it from the attack in the history.
    Lockout(super::Lockout),
    /// The player draws `count` cards for each of `each` (as many as the deck has, if fewer).
    DrawFor {
        count: u32,
        each: Each,
    },
    /// The player attaches a card that passes `filter` from `from` (only the discard pile so
    /// far) to 1 of their Pokémon in `to` (the Bench) whose top card passes `onto`: a choice of
    /// the card, then of the Pokémon.
    Attach {
        from: Zone,
        filter: Filter,
        to: Zone,
        onto: Filter,
    },
    /// The player moves a card attached to 1 of their Pokémon that passes `filter` to another
    /// of their Pokémon (Energy Switch): a choice of the card, then of the Pokémon.
    MoveAttached {
        filter: Filter,
    },
    /// The player devolves 1 of their evolved Pokémon whose top card passes `filter`, putting
    /// the Evolution cards they choose from the top of it into their hand. It can't evolve
    /// again this turn (`devolved_this_turn`).
    Devolve {
        filter: Filter,
    },
    /// The hand of `whose` side goes on the bottom of that player's deck, shuffled first.
    HandToDeckBottom {
        whose: Whose,
    },
    /// The player's opponent draws `count` cards (as many as their deck has, if fewer).
    OpponentDraws {
        count: u32,
    },
    /// The player chooses `count` Pokémon Tools attached to Pokémon in play (both players')
    /// and discards them, each to its owner's discard pile (Tool Scrapper).
    DiscardTools {
        count: Count,
    },
    /// "Choose 1:": the player picks one of the modes, each a list of steps, and its steps run.
    /// A mode whose steps would all do nothing, from what both players can see, isn't offered
    /// (the card rule on effects that would do nothing); with one mode left there's no choice.
    Modes(Vec<Vec<Effect>>),
    /// "During this turn, …": a continuous effect in force for the player for the rest of the
    /// turn (`Source::ThisTurn`, `continuous::this_turn`: a step a played Trainer always runs).
    /// Nothing happens as it runs.
    ThisTurn(Box<super::ContinuousEffect>),
    /// "This Pokémon also does `amount` damage to itself": an attack's self-damage, after its
    /// damage to the opponent (`damage::self_damage`).
    SelfDamage {
        amount: u32,
    },
    /// An attack's damage worked out from its printed sign (`docs/engine.md`, "Non-flat
    /// damage"): `per` for each of `count`, read against the printed damage ("20×", "20+",
    /// "150-"); then the damage order from step 2. It places the attack's damage itself, so
    /// the engine doesn't (`turn::resolve`). Coin flips it counts come first.
    AttackDamage {
        per: u32,
        count: DamageCount,
    },
    /// Damage counters placed by an effect (`docs/engine.md`, "Knock Outs, prizes and attacks"):
    /// `per` counters, or `per` for each of `count`, on `on`. They skip the whole damage order;
    /// only prevention of effects stops them (in an attack: "prevent all effects of attacks"
    /// on the opponent's Pokémon). A Pokémon they bring to its HP is Knocked Out once the
    /// action has resolved (the check ladder).
    Counters {
        per: u32,
        count: Option<DamageCount>,
        on: CountersOn,
    },
    /// Test-only (M6 35): does nothing, standing in for a kind of effect the solver's rules
    /// haven't classified. No real card file uses it (the fast guard).
    Unclassified,
}

/// What an `AttackDamage` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageCount {
    /// The heads of the attack's own coin flips.
    Heads(Flips),
    /// The Prize cards `whose` side has taken (6 less those remaining).
    PrizesTaken(Whose),
    /// The cards in `whose` side's hand.
    CardsInHand(Whose),
}

/// Where `Effect::Counters` puts its damage counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountersOn {
    /// "on your opponent's Active Pokémon".
    OpponentsActive,
    /// "on your opponent's Benched Pokémon in any way you like": one pick of a Benched Pokémon
    /// per counter, in one choice (their order doesn't matter).
    OpponentsBenched,
    /// "on the Attacking Pokémon": the opponent's Pokémon that used the latest attack, wherever
    /// it is now (a `when_damaged_by_an_attack` trigger).
    AttackingPokemon,
}

/// The Pokémon (by bottom card) that used the latest attack, if it's still in play for `side`.
fn attacking_pokemon(s: &Session, side: Player) -> Option<Id> {
    let attacker = s
        .state
        .history
        .iter()
        .rev()
        .find_map(|step| match step.action.kind {
            ActionKind::Attack { player, pokemon, .. } if player == side => Some(pokemon),
            _ => None,
        })?;
    let theirs = &s.state.players[side as usize];
    theirs
        .active
        .iter()
        .chain(&theirs.bench)
        .any(|pk| pk.stack[0] == attacker)
        .then_some(attacker)
}

/// A count that needs no coin flip, read now (`None` for coin heads).
fn count_now(s: &Session, player: Player, count: DamageCount) -> Option<u32> {
    match count {
        DamageCount::Heads(_) => None,
        DamageCount::PrizesTaken(whose) => {
            Some(6u32.saturating_sub(prizes_remaining(&s.state, whose.of(player))))
        }
        DamageCount::CardsInHand(whose) => Some(s.state.players[whose.of(player) as usize].hand.len() as u32),
    }
}

/// Damage counters an effect of the player's puts on `pokemon` (its bottom card), owned by
/// `owner`, unless a prevention of effects stops them.
fn place_counters(
    s: &mut Session,
    player: Player,
    owner: Player,
    pokemon: Id,
    count: u32,
) -> Result<(), EngineError> {
    if count == 0
        || (in_attack(s) && owner != player && super::continuous::attack_effects_prevented(s, owner, pokemon))
    {
        return Ok(());
    }
    s.change(ChangeKind::Counters { pokemon, count })
}

/// How many coins an attack flips for its damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flips {
    /// "Flip n coins."
    Coins(u32),
    /// "Flip a coin until you get tails."
    UntilTails,
}

/// What a `DrawFor` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    /// "for each of your opponent's Benched Pokémon": that side's Benched Pokémon as it draws.
    Benched(Whose),
    /// "for each card you discarded in this way": the cards the player's earlier steps of this
    /// action discarded.
    Discarded,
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
    /// `whose` side has exactly this many Prize cards remaining.
    PrizesRemaining { whose: Whose, n: u32 },
    /// Any of the player's Pokémon were Knocked Out during their opponent's last turn
    /// (`queries::knocked_out_last_turn`).
    KnockedOutLastTurn,
    /// An earlier step of this effect drew a card ("If you drew any cards in this way").
    DrewCards,
    /// The player has a Pokémon with this name in play ("if you have Solrock in play"), or on
    /// the Bench only ("if you have Lunatone on your Bench").
    InPlayNamed { name: &'static str, bench: bool },
    /// `whose` side has `n` or fewer Prize cards remaining ("if your opponent has 3 or fewer
    /// Prize cards remaining").
    PrizesAtMost { whose: Whose, n: u32 },
    /// An earlier step of this effect put a card into a deck ("If they put any cards on the
    /// bottom of their deck in this way").
    PutAnyInDeck,
    /// The Pokémon using the Ability is the player's Active ("if this Pokémon is in the Active
    /// Spot").
    ThisPokemonActive,
    /// An earlier step of this effect switched the player's Active ("If you do", after a
    /// switch).
    Switched,
    /// A Stadium with this name is in play, either player's ("If Festival Grounds is in
    /// play").
    StadiumInPlay(&'static str),
}

impl Condition {
    /// `source` is the card played or the Pokémon using its Ability (any card of it).
    pub(super) fn holds(self, s: &Session, player: Player, source: Id) -> bool {
        match self {
            Condition::ThisPokemonActive => s.state.players[player as usize]
                .active
                .as_ref()
                .is_some_and(|pk| pk.stack.contains(&source)),
            Condition::PrizesRemaining { whose, n } => prizes_remaining(&s.state, whose.of(player)) == n,
            Condition::KnockedOutLastTurn => crate::game::queries::knocked_out_last_turn(&s.state, player),
            Condition::PrizesAtMost { whose, n } => prizes_remaining(&s.state, whose.of(player)) <= n,
            Condition::DrewCards => s.building.as_ref().is_some_and(|b| {
                b.action.changes.iter().any(
                    |c| matches!(&c.kind, ChangeKind::Draw { player: p, cards } if *p == player && !cards.is_empty()),
                )
            }),
            Condition::Switched => s.building.as_ref().is_some_and(|b| {
                b.action
                    .changes
                    .iter()
                    .any(|c| matches!(c.kind, ChangeKind::Switch { player: p, .. } if p == player))
            }),
            Condition::PutAnyInDeck => s.building.as_ref().is_some_and(|b| {
                b.action
                    .changes
                    .iter()
                    .any(|c| matches!(&c.kind, ChangeKind::ToDeck { cards, .. } if !cards.is_empty()))
            }),
            Condition::StadiumInPlay(name) => s
                .state
                .stadium
                .iter()
                .any(|&id| s.card(id).is_some_and(|c| c.name == name)),
            Condition::InPlayNamed { name, bench } => {
                let me = &s.state.players[player as usize];
                me.active
                    .iter()
                    .filter(|_| !bench)
                    .chain(&me.bench)
                    .any(|pk| pk.stack.last().and_then(|&id| s.card(id)).is_some_and(|c| c.name == name))
            }
        }
    }

    /// Whether what both players can see shows the condition can't hold when its step runs.
    fn cannot_hold(self, s: &Session, player: Player) -> bool {
        match self {
            Condition::PrizesRemaining { .. } | Condition::PrizesAtMost { .. } => false,
            // The history is public and no step changes it.
            Condition::KnockedOutLastTurn => !crate::game::queries::knocked_out_last_turn(&s.state, player),
            Condition::DrewCards => s.state.players[player as usize].deck.size() == 0,
            // The table is public, but a step before this one may change it.
            Condition::InPlayNamed { .. }
            | Condition::StadiumInPlay(_)
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::Switched => false,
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
    /// A Pokémon card's stage (with `Pokemon`: a Basic Pokémon, a Stage 1 Pokémon, …).
    Stage(Stage),
    /// An Evolution Pokémon card: Stage 1 or Stage 2.
    Evolution,
    /// An Energy card, Basic or Special.
    Energy,
    /// Printed HP at most this.
    HpAtMost(u32),
    /// No Rule Box (Pokémon ex, Mega Evolution Pokémon ex).
    NoRuleBox,
    /// A Supporter card.
    Supporter,
    /// An Item card.
    Item,
    /// A Pokémon Tool card.
    Tool,
    /// A Stadium card.
    Stadium,
    /// A Basic Energy card.
    BasicEnergy,
    /// Of this type: a Pokémon of it, or an Energy that provides it ("Basic Fighting
    /// Energy", "Basic Fighting Pokémon").
    OfType(Type),
    /// A Tera Pokémon.
    Tera,
    /// An Ancient Pokémon.
    Ancient,
    /// A Pokémon ex (Mega Evolution Pokémon ex too).
    Ex,
    /// A trainer's Pokémon ("Lillie's Pokémon"): its name starts with this and a space.
    Trainers(&'static str),
    /// Not a card with this name ("except any Pecharunt ex").
    NotNamed(&'static str),
}

/// A Pokémon card's stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Basic,
    Stage1,
    Stage2,
}

impl Stage {
    /// As `cards.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Basic => "Basic",
            Stage::Stage1 => "Stage 1",
            Stage::Stage2 => "Stage 2",
        }
    }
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

/// How many cards a step takes: between `min` and `max` (fewer when there aren't that many).
/// `up_to` marks a printed "up to": `min` is then 1, what a Trainer or an Ability takes, and
/// `least` gives the minimum where it is used. The raw minimum is private: always read it
/// through `least()`, which knows an attack's "up to" may take 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    min: u32,
    pub max: u32,
    pub up_to: bool,
}

impl Count {
    pub fn new(min: u32, max: u32, up_to: bool) -> Count {
        Count { min, max, up_to }
    }

    /// The least the player takes when they can. "Up to" in an attack may take 0; in a Trainer
    /// or an Ability it takes at least 1 (TPCi Rules Team 2026-02-19,
    /// https://compendium.pokegym.net/ruling/2301/; owner 2026-12-07). A deck search with it
    /// may still find none (the deck is hidden): that is the search's own rule, not this.
    pub fn least(self, in_attack: bool) -> u32 {
        if self.up_to && in_attack { 0 } else { self.min }
    }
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
            Property::Stage(stage) => card.stage.as_deref() == Some(stage.name()),
            Property::Evolution => {
                matches!(card.stage.as_deref(), Some(s) if s == Stage::Stage1.name() || s == Stage::Stage2.name())
            }
            Property::Energy => card.kind == Kind::Energy,
            Property::HpAtMost(hp) => card.hp.is_some_and(|h| h <= *hp),
            Property::NoRuleBox => card.rule_box().is_none(),
            Property::Supporter => card.is_supporter(),
            Property::Item => card.kind == Kind::Trainer && card.trainer.as_deref() == Some("Item"),
            Property::Tool => card.is_tool(),
            Property::Stadium => card.is_stadium(),
            Property::BasicEnergy => card.kind == Kind::Energy && card.basic,
            Property::OfType(t) => match card.kind {
                Kind::Pokemon => card.types.iter().any(|name| name == t.name()),
                Kind::Energy => card.provides.as_deref() == Some(t.name()),
                _ => false,
            },
            Property::Tera => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Tera"),
            Property::Ancient => {
                card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Ancient")
            }
            Property::Ex => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "ex"),
            Property::Trainers(trainer) => {
                card.kind == Kind::Pokemon
                    && card
                        .name
                        .strip_prefix(trainer)
                        .is_some_and(|rest| rest.starts_with(' '))
            }
            Property::NotNamed(name) => card.name != *name,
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
        rules: crate::cards::dsl::AttackRules {
            unless: None,
            no_weakness_or_resistance: false,
            no_effects_on_defending: false,
        },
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
    if data.ace_spec
        && let Some(reason) = super::continuous::ace_spec_restricted(s, player)
    {
        return Err(reason);
    }
    if data.trainer.as_deref() == Some("Item") && super::lockout::lockouts(s, player).items {
        return Err(Reason::ItemsLockedOut);
    }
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
/// a card file and no restriction removed it (the Has Ability query).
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
    if let Some(reason) = super::continuous::ability_removed(s, pk.stack[0]) {
        return Err(reason);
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
    if !script.conditions.iter().all(|c| c.holds(s, player, source)) {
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
    if script_does_nothing(s, player, source, script) {
        return Err(Reason::WouldHaveNoEffect);
    }
    Ok(())
}

/// Whether what both players can see shows every step of a script would do nothing.
pub(super) fn script_does_nothing(s: &Session, player: Player, source: Id, script: &Script) -> bool {
    let nothing = |(i, e): (usize, &Effect)| does_nothing(s, player, source, &script.steps[..i], e);
    !script.steps.is_empty() && script.steps.iter().enumerate().all(nothing)
}

/// Whether the conditions a step's text sets for playing the card hold (Rare Candy: a Basic
/// that can evolve now, and a Stage 2 in hand for it).
fn condition_met(s: &Session, player: Player, effect: &Effect) -> bool {
    match effect {
        Effect::EvolveSkippingStage1 => !stage_2_targets(s, player).is_empty(),
        Effect::Modes(modes) => modes
            .iter()
            .any(|mode| mode.iter().all(|e| condition_met(s, player, e))),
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
pub fn skips_stage_1(cards: &Cards, card: &Card, basic: &str) -> bool {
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
/// `before` are the script's steps ahead of this one.
fn does_nothing(s: &Session, player: Player, card: Id, before: &[Effect], effect: &Effect) -> bool {
    let me = &s.state.players[player as usize];
    let opponent = &s.state.players[Whose::Opponents.of(player) as usize];
    match effect {
        Effect::Discard { count, filter, .. } => {
            let passing = discardable(s, player, card, filter);
            passing == 0 || passing < count.least(in_attack(s))
        }
        Effect::Search {
            from: Zone::Discard,
            filter,
            to,
            ..
        } => discard_found(s, player, filter).is_empty() || room(s, player, *to) == 0,
        Effect::Search { to, .. } => me.deck.size() == 0 || room(s, player, *to) == 0,
        // "Then, shuffle your deck" only follows a search: on its own it isn't an effect.
        Effect::ShuffleDeck => true,
        Effect::SwitchActive {
            whose,
            filter,
            active,
        } => {
            let side = &s.state.players[whose.of(player) as usize];
            let active_passes = side
                .active
                .as_ref()
                .and_then(|pk| pk.stack.last())
                .and_then(|&id| s.card(id))
                .is_some_and(|c| active.passes(c));
            !active_passes || switchable(s, whose.of(player), filter).is_empty()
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
            // "If they put any cards … in this way", "If you do": not when every earlier step
            // does nothing.
            let none_put = matches!(condition, Condition::PutAnyInDeck | Condition::Switched)
                && before
                    .iter()
                    .enumerate()
                    .all(|(i, e)| does_nothing(s, player, card, &before[..i], e));
            condition.cannot_hold(s, player) || none_put || does_nothing(s, player, card, before, then)
        }
        Effect::ShuffleThisPokemonIntoDeck => false,
        Effect::SpecialCondition { whose, .. } => s.state.players[whose.of(player) as usize].active.is_none(),
        Effect::FlipCoin { .. } => false,
        Effect::DrawUntil { hand_size } => {
            let others = me.hand.iter().filter(|&&id| id != card).count() as u32;
            me.deck.size() == 0 || others >= *hand_size
        }
        Effect::DrawFor { each, .. } => {
            me.deck.size() == 0
                || match each {
                    Each::Benched(whose) => s.state.players[whose.of(player) as usize].bench.is_empty(),
                    // Nothing to count unless an earlier step can discard.
                    Each::Discarded => before
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| matches!(e, Effect::Discard { .. }))
                        .all(|(i, e)| does_nothing(s, player, card, &before[..i], e)),
                }
        }
        Effect::Attach {
            from: Zone::Discard,
            filter,
            to,
            onto,
        } => discard_found(s, player, filter).is_empty() || attach_targets(s, player, *to, onto).is_empty(),
        Effect::Attach { .. } => false,
        Effect::MoveAttached { filter } => movable_attached(s, player, filter).is_empty(),
        Effect::Devolve { filter } => devolve_targets(s, player, filter).is_empty(),
        Effect::HandToDeckBottom { whose } => s.state.players[whose.of(player) as usize].hand.is_empty(),
        Effect::OpponentDraws { .. } => opponent.deck.size() == 0,
        Effect::DiscardTools { .. } => tools_in_play(s, player).is_empty(),
        Effect::Modes(modes) => modes.iter().all(|mode| mode_does_nothing(s, player, card, mode)),
        Effect::MoreDamageThisTurn { .. }
        | Effect::ThisTurn(_)
        | Effect::Lockout(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Unclassified => false,
        Effect::Counters { on, .. } => {
            let theirs = &opponent;
            match on {
                CountersOn::OpponentsActive => theirs.active.is_none(),
                CountersOn::OpponentsBenched => theirs.bench.is_empty(),
                CountersOn::AttackingPokemon => attacking_pokemon(s, 1 - player).is_none(),
            }
        }
    }
}

/// The side's Benched Pokémon (by bottom card) whose top card passes `filter`.
fn switchable(s: &Session, side: Player, filter: &Filter) -> Vec<Id> {
    s.state.players[side as usize]
        .bench
        .iter()
        .filter(|pk| {
            pk.stack
                .last()
                .and_then(|&id| s.card(id))
                .is_some_and(|c| filter.passes(c))
        })
        .map(|pk| pk.stack[0])
        .collect()
}

/// Whether every step of a mode would do nothing (its earlier steps are its `before`).
fn mode_does_nothing(s: &Session, player: Player, card: Id, mode: &[Effect]) -> bool {
    mode.iter()
        .enumerate()
        .all(|(i, e)| does_nothing(s, player, card, &mode[..i], e))
}

/// The modes of a "Choose 1" the player is offered, by index: those whose conditions hold and
/// that wouldn't do nothing.
fn offered_modes(s: &Session, player: Player, modes: &[Vec<Effect>]) -> Vec<usize> {
    let card = building_source(s);
    (0..modes.len())
        .filter(|&i| {
            modes[i].iter().all(|e| condition_met(s, player, e))
                && !mode_does_nothing(s, player, card, &modes[i])
        })
        .collect()
}

/// The card played or the Pokémon using its Ability in the action being built: not one of the
/// hand's other cards (`Id::MAX` for none).
fn building_source(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::PlayCard { card, .. }) | Some(ActionKind::AttachEnergy { card, .. }) => *card,
        Some(ActionKind::UseAbility { pokemon, .. }) => *pokemon,
        Some(ActionKind::UseStadium { card, .. }) => *card,
        _ => Id::MAX,
    }
}

/// The place of a "During this turn" effect that runs now among those of the script of the
/// card being played (`Script::during_this_turn`). None outside a `playCard`.
fn this_turn_place(s: &Session, effect: &super::ContinuousEffect) -> Option<usize> {
    let Some(ActionKind::PlayCard { card, .. }) = s.building.as_ref().map(|b| &b.action.kind) else {
        return None;
    };
    let script = s.card(*card).and_then(|c| cards::of(&c.id)?.effect.script())?;
    script.during_this_turn().iter().position(|e| **e == *effect)
}

/// A mode's steps, next in the queue.
fn queue_mode(s: &mut Session, player: Player, mode: &[Effect]) {
    for effect in mode.iter().rev() {
        s.queue.push_front(Step::Effect {
            player,
            effect: effect.clone(),
        });
    }
}

/// Whether the step runs inside an attack (its text), not a Trainer, an Ability or a trigger.
fn in_attack(s: &Session) -> bool {
    matches!(
        s.building.as_ref().map(|b| &b.action.kind),
        Some(ActionKind::Attack { .. })
    )
}

/// How many of the player's other cards in hand pass `filter` (`card` is the one played).
fn discardable(s: &Session, player: Player, card: Id, filter: &Filter) -> u32 {
    s.state.players[player as usize]
        .hand
        .iter()
        .filter(|&&id| id != card && s.card(id).is_some_and(|c| filter.passes(c)))
        .count() as u32
}

fn can_pay(s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
    match cost {
        Effect::Discard {
            from: Zone::Hand,
            count,
            filter,
        } => discardable(s, player, card, filter) >= count.least(in_attack(s)),
        _ => false,
    }
}

/// The player's Pokémon in `to` (the Bench, or the Active Spot) whose top card passes `onto`,
/// by bottom card.
fn attach_targets(s: &Session, player: Player, to: Zone, onto: &Filter) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    let pokemon: Vec<&crate::game::state::Pokemon> = match to {
        Zone::Bench => me.bench.iter().collect(),
        Zone::Active => me.active.iter().collect(),
        _ => me.active.iter().chain(&me.bench).collect(),
    };
    pokemon
        .into_iter()
        .filter(|pk| {
            pk.stack
                .last()
                .and_then(|&id| s.card(id))
                .is_some_and(|c| onto.passes(c))
        })
        .map(|pk| pk.stack[0])
        .collect()
}

/// The cards attached to the player's Pokémon that pass `filter`, the Active's first; none
/// with fewer than 2 Pokémon in play (no other Pokémon to move one to).
fn movable_attached(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    if me.active.iter().count() + me.bench.len() < 2 {
        return Vec::new();
    }
    me.active
        .iter()
        .chain(&me.bench)
        .flat_map(|pk| pk.attached.iter().copied())
        .filter(|&id| s.card(id).is_some_and(|c| filter.passes(c)))
        .collect()
}

/// The player's Pokémon in play (by bottom card) but the one `card` is attached to, the
/// Active first.
fn other_pokemon(s: &Session, player: Player, card: Id) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| !pk.attached.contains(&card))
        .map(|pk| pk.stack[0])
        .collect()
}

/// Every Pokémon Tool attached to a Pokémon in play, both players' (the player's first, each
/// side's Active first).
fn tools_in_play(s: &Session, player: Player) -> Vec<Id> {
    [player, 1 - player]
        .into_iter()
        .map(|p| &s.state.players[p as usize])
        .flat_map(|me| me.active.iter().chain(&me.bench))
        .flat_map(|pk| pk.attached.iter().copied())
        .filter(|&id| s.card(id).is_some_and(Card::is_tool))
        .collect()
}

/// The player's evolved Pokémon (2 or more cards in the stack) whose top card passes `filter`,
/// by bottom card, the Active first.
fn devolve_targets(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| pk.stack.len() > 1)
        .filter(|pk| {
            pk.stack
                .last()
                .and_then(|&id| s.card(id))
                .is_some_and(|c| filter.passes(c))
        })
        .map(|pk| pk.stack[0])
        .collect()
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

/// The script a player runs by using the Stadium in play, and the Stadium's card.
pub(super) fn stadium_use(s: &Session) -> Result<(Id, &'static Script), Reason> {
    let &card = s.state.stadium.last().ok_or(Reason::NoStadium)?;
    let script = s
        .card(card)
        .and_then(|c| cards::of(&c.id))
        .and_then(|def| def.stadium_use.as_ref())
        .ok_or(Reason::StadiumUnsupported)?;
    Ok((card, script))
}

/// Whether the player can use the Stadium in play now: once during each player's turn (that
/// Stadium; a Stadium played after it is another card), then its script's conditions. Not an
/// Ability: what stops Abilities doesn't stop it.
pub(super) fn check_stadium_use(s: &Session, player: Player) -> Result<(), Reason> {
    let (card, script) = stadium_use(s)?;
    if stadium_used_this_turn(&s.state, player, card) {
        return Err(Reason::StadiumAlreadyUsed);
    }
    check_script(s, player, card, script)
}

/// The steps of a checked `UseStadium`.
pub(super) fn stadium_steps(s: &Session, player: Player) -> Vec<Step> {
    let (card, script) = stadium_use(s).expect("checked");
    let mut steps = vec![Step::UseStadium { player, card }];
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

/// The steps of an attach trigger that fires (`docs/engine.md`, "Attach trigger"): the
/// Energy `card` just attached from the hand by `attachEnergy`, whose action is still open,
/// to the Pokémon `onto` (any card of it). Empty when the card has no attach trigger or the
/// Pokémon's top card doesn't pass its `onto`, or when what both players can see shows its
/// script would do nothing (the same check as cards and Abilities: Telepathic Psychic Energy
/// with a full Bench neither searches nor shuffles); else its script, then the end of the
/// action.
pub(super) fn attach_steps(s: &Session, player: Player, card: Id, onto: Id) -> Vec<Step> {
    let trigger = match effect(s, card) {
        Some(CardEffect::Energy(energy)) => energy.on_attach.as_ref(),
        _ => None,
    };
    let Some(trigger) = trigger else {
        return Vec::new();
    };
    let me = &s.state.players[player as usize];
    let top = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&onto))
        .and_then(|pk| s.card(*pk.stack.last()?));
    if !trigger
        .onto
        .as_ref()
        .is_none_or(|f| top.is_some_and(|c| f.passes(c)))
    {
        return Vec::new();
    }
    let script = &trigger.script;
    if script_does_nothing(s, player, card, script) {
        return Vec::new();
    }
    let mut steps: Vec<Step> = script
        .costs
        .iter()
        .chain(&script.steps)
        .map(|effect| Step::Effect {
            player,
            effect: effect.clone(),
        })
        .collect();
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
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::UseAbility { player, pokemon } => {
            s.begin(ActionKind::UseAbility { player, pokemon })?;
            Ok(None)
        }
        Step::UseStadium { player, card } => {
            s.begin(ActionKind::UseStadium { player, card })?;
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
                let max = count.max.min(hand.len() as u32);
                let min = count.least(in_attack(s)).min(max);
                if max == 0 {
                    return Ok(None);
                }
                if hand.len() as u32 == min {
                    discard(s, hand)?;
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Discard,
                    options: hand.into_iter().map(Pick::Card).collect(),
                    min,
                    max,
                    only: Vec::new(),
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
                // Only known top and bottom cards left: every unseen card is outside the deck.
                if count == 0 {
                    return look_at_deck(s, player, effect.clone(), Some(Vec::new()), Vec::new());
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
                to: to @ (Zone::Hand | Zone::Deck),
                ..
            } => {
                // The discard pile is public: its cards have ids, so the options are cards.
                let found = discard_found(s, player, filter);
                let max = count.max.min(found.len() as u32).min(room(s, player, to));
                let min = count.least(in_attack(s)).min(max);
                if max == 0 {
                    return Ok(None);
                }
                if found.len() as u32 == min {
                    put_found(s, found, to)?;
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Search,
                    options: found.into_iter().map(Pick::Card).collect(),
                    min,
                    max,
                    only: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ShuffleDeck => {
                s.change(ChangeKind::Shuffle { player })?;
                Ok(None)
            }
            Effect::SwitchActive {
                whose,
                ref filter,
                ref active,
            } => {
                let side = whose.of(player);
                let bench = switchable(s, side, filter);
                let active_passes = s.state.players[side as usize]
                    .active
                    .as_ref()
                    .and_then(|pk| pk.stack.last())
                    .and_then(|&id| s.card(id))
                    .is_some_and(|c| active.passes(c));
                // A card's switch is checked before (`does_nothing`); an attack's switch with
                // an empty Bench, or an Active that doesn't pass, does nothing.
                if bench.is_empty() || !active_passes {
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
                    only: Vec::new(),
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
                    Some((condition, n)) if condition.holds(s, player, building_source(s)) => n,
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
            Effect::DrawFor { count, each } => {
                let n = match each {
                    Each::Benched(whose) => s.state.players[whose.of(player) as usize].bench.len() as u32,
                    Each::Discarded => discarded_in_this_action(s, player),
                };
                let count = (count * n).min(s.state.players[player as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(player, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::DiscardTools { count } => {
                let tools = tools_in_play(s, player);
                if tools.is_empty() {
                    return Ok(None);
                }
                let n = tools.len() as u32;
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Discard,
                    options: tools.into_iter().map(Pick::Card).collect(),
                    min: count.least(in_attack(s)).min(n),
                    max: count.max.min(n),
                    only: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::OpponentDraws { count } => {
                let them = Whose::Opponents.of(player);
                let count = count.min(s.state.players[them as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(them, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::HandToDeckBottom { whose } => {
                // Shuffled first, so no one knows their order: one bottom group.
                let hand = s.state.players[whose.of(player) as usize].hand.clone();
                if !hand.is_empty() {
                    s.change(ChangeKind::ToDeck {
                        cards: hand,
                        pos: DeckPos::BottomGroup,
                    })?;
                }
                Ok(None)
            }
            Effect::Attach {
                from: Zone::Discard,
                ref filter,
                to,
                ref onto,
            } => {
                let found = discard_found(s, player, filter);
                // A card's attach is checked before (`does_nothing`); an attack's does nothing
                // without a card or a Pokémon for it.
                if found.is_empty() || attach_targets(s, player, to, onto).is_empty() {
                    return Ok(None);
                }
                if let [card] = found[..] {
                    s.queue.push_front(Step::AttachOnto {
                        player,
                        card,
                        effect: effect.clone(),
                    });
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Search,
                    options: found.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::MoveAttached { ref filter } => {
                let found = movable_attached(s, player, filter);
                if found.is_empty() {
                    return Ok(None);
                }
                if let [card] = found[..] {
                    s.queue.push_front(Step::AttachOnto {
                        player,
                        card,
                        effect: effect.clone(),
                    });
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Attached,
                    options: found.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Devolve { ref filter } => {
                let targets = devolve_targets(s, player, filter);
                if targets.is_empty() {
                    return Ok(None);
                }
                if let [pokemon] = targets[..] {
                    s.queue.push_front(Step::DevolveTo { player, pokemon });
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: targets.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::SelfDamage { amount } => {
                if let Some(pk) = &s.state.players[player as usize].active {
                    let attacker = pk.stack[0];
                    let amount = super::damage::self_damage(s, player, attacker, amount);
                    if amount > 0 {
                        s.change(ChangeKind::Damage {
                            pokemon: attacker,
                            amount,
                        })?;
                    }
                }
                Ok(None)
            }
            Effect::AttackDamage { per, count } => match count {
                DamageCount::Heads(flips) => {
                    s.queue.push_front(Step::DamageFlip {
                        player,
                        per,
                        flips,
                        heads: 0,
                        flipped: 0,
                    });
                    Ok(None)
                }
                DamageCount::PrizesTaken(_) | DamageCount::CardsInHand(_) => {
                    let n = count_now(s, player, count).expect("no coin flip");
                    super::turn::place_attack_damage(s, player, per * n)?;
                    Ok(None)
                }
            },
            Effect::Counters { per, count, on } => {
                let n = match count {
                    None => per,
                    Some(count) => match count_now(s, player, count) {
                        Some(c) => per * c,
                        None => return Err(EngineError::Unsupported(unsupported(effect))),
                    },
                };
                let owner = 1 - player;
                let theirs = &s.state.players[owner as usize];
                match on {
                    CountersOn::OpponentsActive => {
                        if let Some(pokemon) = theirs.active.as_ref().map(|pk| pk.stack[0]) {
                            place_counters(s, player, owner, pokemon, n)?;
                        }
                        Ok(None)
                    }
                    CountersOn::AttackingPokemon => {
                        if let Some(pokemon) = attacking_pokemon(s, owner) {
                            place_counters(s, player, owner, pokemon, n)?;
                        }
                        Ok(None)
                    }
                    CountersOn::OpponentsBenched => {
                        let bench: Vec<Id> = theirs.bench.iter().map(|pk| pk.stack[0]).collect();
                        match bench[..] {
                            [] => Ok(None),
                            [pokemon] => {
                                place_counters(s, player, owner, pokemon, n)?;
                                Ok(None)
                            }
                            _ if n == 0 => Ok(None),
                            _ => {
                                // Each Benched Pokémon listed once per counter: an answer is
                                // how many go on each.
                                let options = (0..n)
                                    .flat_map(|_| bench.iter().map(|&id| Pick::Card(id)))
                                    .collect();
                                let choice = Choice {
                                    player,
                                    kind: ChoiceKind::InPlay,
                                    options,
                                    min: n,
                                    max: n,
                                    only: Vec::new(),
                                };
                                s.wait(step, Pause::Choice(choice))
                            }
                        }
                    }
                }
            }
            Effect::ThisTurn(ref effect) => {
                // Marks it in force: `continuous::this_turn` reads the mark (M8 12).
                if let Some(at) = this_turn_place(s, effect) {
                    s.change(ChangeKind::Choose {
                        what: super::continuous::DURING_THIS_TURN.into(),
                        value: at.to_string(),
                    })?;
                }
                Ok(None)
            }
            Effect::MoreDamageThisTurn { .. } | Effect::Lockout(_) | Effect::Unclassified => Ok(None),
            Effect::Modes(ref modes) => match offered_modes(s, player, modes)[..] {
                [] => Ok(None),
                [only] => {
                    queue_mode(s, player, &modes[only]);
                    Ok(None)
                }
                ref offered => {
                    let choice = Choice {
                        player,
                        kind: ChoiceKind::Mode,
                        options: offered.iter().map(|&i| Pick::Count(i as u32)).collect(),
                        min: 1,
                        max: 1,
                        only: Vec::new(),
                    };
                    s.wait(step, Pause::Choice(choice))
                }
            },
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
                    only: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::When { condition, then } => {
                if condition.holds(s, player, building_source(s)) {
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
                    let target = whose.of(player);
                    // "can't be affected by any Special Conditions" (Festival Grounds), or
                    // "Prevent all effects of attacks used by your opponent's Pokémon" (Mist
                    // Energy) for an attack's on the opponent's Pokémon.
                    if super::continuous::protected_from_conditions(s, pokemon)
                        || (in_attack(s)
                            && target != player
                            && super::continuous::attack_effects_prevented(s, target, pokemon))
                    {
                        return Ok(None);
                    }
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
        Step::DamageFlip { .. } => {
            let chance = Chance {
                kind: ChanceKind::CoinFlip,
                pool: Vec::new(),
                unknown: None,
            };
            s.wait(step, Pause::Chance(chance))
        }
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
            // The pool can hold the unknown cards outside the deck too (owner, 2026-11-29):
            // a part finds at most the cards left in the deck, none once it is empty.
            let left = s.state.players[player as usize].deck.count;
            let max = count
                .max
                .min(found.len() as u32)
                .min(room(s, player, to))
                .min(left);
            if max == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Search,
                // The deck is hidden: an "up to" search may find none.
                min: if count.up_to { 0 } else { count.min.min(max) },
                max,
                options: found,
                only: Vec::new(),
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
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::AttachOnto {
            player,
            card,
            effect: Effect::Attach { to, ref onto, .. },
        } => {
            let targets = attach_targets(s, player, to, onto);
            if let [only] = targets[..] {
                return attach(s, card, only).map(|()| None);
            }
            let choice = Choice {
                player,
                kind: match to {
                    Zone::Bench => ChoiceKind::Benched,
                    _ => ChoiceKind::InPlay,
                },
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::AttachOnto {
            player,
            card,
            effect: Effect::MoveAttached { .. },
        } => {
            let targets = other_pokemon(s, player, card);
            if let [only] = targets[..] {
                return attach(s, card, only).map(|()| None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::DevolveTo { player, pokemon } => {
            // The cards it can devolve to: every card of its stack but the top one.
            let below = devolve_options(s, player, pokemon);
            if let [only] = below[..] {
                return devolve(s, player, pokemon, only).map(|()| None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Devolve,
                options: below.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        step => unreachable!("{step:?} isn't an effect step"),
    }
}

/// The cards the Pokémon whose bottom card is `pokemon` can devolve to: each card of its stack
/// below the top, top first.
fn devolve_options(s: &Session, player: Player, pokemon: Id) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == pokemon)
        .expect("a devolve target is in play");
    pk.stack[..pk.stack.len() - 1].iter().rev().copied().collect()
}

/// The Evolution cards above `to` on the Pokémon whose bottom card is `pokemon` into the hand,
/// top first. The fold clears its Special Conditions (devolving, owner 2026-12-04).
fn devolve(s: &mut Session, player: Player, pokemon: Id, to: Id) -> Result<(), EngineError> {
    let me = &s.state.players[player as usize];
    let stack = &me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == pokemon)
        .expect("a devolve target is in play")
        .stack;
    let i = stack
        .iter()
        .position(|&id| id == to)
        .expect("a card of its stack");
    let cards = stack[i + 1..].iter().rev().copied().collect();
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Hand),
    })
}

/// `card` attached to the Pokémon whose bottom card is `onto`.
fn attach(s: &mut Session, card: Id, onto: Id) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Attached { on: onto }),
    })
}

/// The cards the player's earlier steps of this action moved to their discard pile (the card
/// being played moves there only at the end).
fn discarded_in_this_action(s: &Session, player: Player) -> u32 {
    let Some(building) = s.building.as_ref() else {
        return 0;
    };
    building
        .action
        .changes
        .iter()
        .filter_map(|c| match &c.kind {
            ChangeKind::Move { cards, to } if to.zone == Zone::Discard => Some(cards),
            _ => None,
        })
        .flatten()
        .filter(|&&id| s.state.cards.get(&id).is_some_and(|info| info.owner == player))
        .count() as u32
}

/// Cards found in the discard pile into `to`: a `move` into the hand, or a `toDeck` into the
/// deck's pool.
fn put_found(s: &mut Session, cards: Vec<Id>, to: Zone) -> Result<(), EngineError> {
    match to {
        Zone::Deck => s.change(ChangeKind::ToDeck {
            cards,
            pos: DeckPos::Pool,
        }),
        to => s.change(ChangeKind::Move { cards, to: at(to) }),
    }
}

/// The player looks at their deck (`contents` when the session knows them), and the search
/// finds among `pool`. Both are the pool without the deck's known top and bottom cards: they
/// rejoin it as the player looks (the search ends with a shuffle), so both gain them here.
fn look_at_deck(
    s: &mut Session,
    player: Player,
    effect: Effect,
    contents: Option<Contents>,
    pool: Contents,
) -> Result<Option<Pause>, EngineError> {
    let contents = contents.and_then(|c| with_known_cards(&s.state, player, c));
    let pool = with_known_cards(&s.state, player, pool.clone()).unwrap_or(pool);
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
            "a search of anything but the deck, or of the discard pile into anywhere but the hand or the deck"
        }
        Effect::Attach { .. } => "an attach from anywhere but the discard pile",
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
        | Effect::DrawFor { .. }
        | Effect::Devolve { .. }
        | Effect::MoveAttached { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::DiscardTools { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Modes(_)
        | Effect::ThisTurn(_)
        | Effect::Lockout(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Unclassified => {
            unreachable!("always supported")
        }
        Effect::Counters { .. } => "a count of damage counters from coin flips",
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
        (
            &Step::DamageFlip {
                player,
                per,
                flips,
                heads,
                flipped,
            },
            Input::Outcome(Outcome::Coin(result)),
        ) => {
            s.change(ChangeKind::CoinFlip { result })?;
            let (heads, flipped) = (heads + u32::from(result == Coin::Heads), flipped + 1);
            let more = match flips {
                Flips::Coins(n) => flipped < n,
                Flips::UntilTails => result == Coin::Heads,
            };
            if more {
                s.queue.push_front(Step::DamageFlip {
                    player,
                    per,
                    flips,
                    heads,
                    flipped,
                });
                return Ok(());
            }
            return super::turn::place_attack_damage(s, player, per * heads);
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
        Step::AttachOnto { card, .. } => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            return attach(s, card, onto);
        }
        Step::DevolveTo { player, pokemon } => {
            let to = card_pick(picks.into_iter().next().expect("min 1"));
            return devolve(s, player, pokemon, to);
        }
        step => unreachable!("{step:?} doesn't wait for a choice"),
    };
    match effect {
        // "Up to": none chosen.
        Effect::Discard { .. }
        | Effect::DiscardTools { .. }
        | Effect::Search {
            from: Zone::Discard, ..
        } if picks.is_empty() => Ok(()),
        Effect::Discard { .. } | Effect::DiscardTools { .. } => {
            let cards = picks.into_iter().map(card_pick).collect();
            discard(s, cards)
        }
        Effect::Search {
            from: Zone::Discard,
            to,
            ..
        } => {
            let cards = picks.into_iter().map(card_pick).collect();
            put_found(s, cards, to)
        }
        Effect::Attach { .. } | Effect::MoveAttached { .. } => {
            let card = card_pick(picks.into_iter().next().expect("min 1"));
            s.queue.push_front(Step::AttachOnto { player, card, effect });
            Ok(())
        }
        Effect::Devolve { .. } => {
            let pokemon = card_pick(picks.into_iter().next().expect("min 1"));
            s.queue.push_front(Step::DevolveTo { player, pokemon });
            Ok(())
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
        Effect::SwitchActive { whose, .. } => {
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
        Effect::Modes(modes) => {
            let Some(Pick::Count(mode)) = picks.into_iter().next() else {
                unreachable!("a mode is picked by its index")
            };
            queue_mode(s, player, &modes[mode as usize]);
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
        | Effect::DrawFor { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::ThisTurn(_)
        | Effect::Lockout(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Unclassified => {
            unreachable!("this step has no choice")
        }
        Effect::Counters { .. } => {
            let owner = 1 - player;
            let bench: Vec<Id> = s.state.players[owner as usize]
                .bench
                .iter()
                .map(|pk| pk.stack[0])
                .collect();
            for pokemon in bench {
                let count = picks.iter().filter(|p| **p == Pick::Card(pokemon)).count() as u32;
                place_counters(s, player, owner, pokemon, count)?;
            }
            Ok(())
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

#[cfg(test)]
mod tests {
    use crate::cards::dsl::*;
    use crate::cards::testing::cards;

    fn passes(filter: Filter, print: &str) -> bool {
        filter.passes(cards().of_print(print).unwrap())
    }

    const MAKUHITA: &str = "MEG-72"; // Basic
    const HARIYAMA: &str = "MEG-73"; // Stage 1
    const ALAKAZAM: &str = "MEG-56"; // Stage 2
    const FIGHTING: &str = "MEE-14"; // Basic Energy
    const MIST: &str = "TEF-161"; // Special Energy
    const RARE_CANDY: &str = "MEG-125";

    #[test]
    fn a_stage_passes_only_pokemon_of_that_stage() {
        assert!(passes(pokemon().of_stage(Stage1), HARIYAMA));
        assert!(!passes(pokemon().of_stage(Stage1), MAKUHITA));
        assert!(!passes(pokemon().of_stage(Stage1), ALAKAZAM));
        assert!(passes(pokemon().of_stage(Stage2), ALAKAZAM));
        assert!(!passes(pokemon().of_stage(Stage2), HARIYAMA));
        assert!(passes(basic_pokemon(), MAKUHITA));
        assert!(!passes(basic_pokemon(), HARIYAMA));
    }

    #[test]
    fn an_evolution_pokemon_is_stage_1_or_stage_2() {
        assert!(passes(evolution_pokemon(), HARIYAMA));
        assert!(passes(evolution_pokemon(), ALAKAZAM));
        assert!(!passes(evolution_pokemon(), MAKUHITA));
        assert!(!passes(evolution_pokemon(), RARE_CANDY));
    }

    #[test]
    fn an_energy_card_is_basic_or_special() {
        assert!(passes(energy(), FIGHTING));
        assert!(passes(energy(), MIST));
        assert!(!passes(energy(), MAKUHITA));
        assert!(!passes(energy(), RARE_CANDY));
        assert!(!passes(basic_energy(), MIST));
    }

    #[test]
    fn on_the_bench_counts_only_benched_pokemon_with_the_name() {
        use crate::cards::testing::facing;
        const LUNATONE: &str = "MEG-74";
        const SOLROCK: &str = "MEG-75";
        // Lunatone Active, Solrock Benched.
        let s = facing(&[LUNATONE, SOLROCK], 1, &[], 0);
        let source = s.state().players[0].active.as_ref().unwrap().stack[0];
        let holds = |c: Condition| c.holds(&s, 0, source);
        assert!(holds(in_play_named("Lunatone")));
        assert!(!holds(in_play_named("Lunatone").on_bench()));
        assert!(holds(in_play_named("Solrock").on_bench()));
    }
}
