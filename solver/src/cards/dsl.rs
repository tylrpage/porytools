//! The words card files write their effects in. Each builds plain engine data
//! (`engine::Effect`), so a half-run effect can be cloned and held.
//!
//! A script is a list of steps run in order. `only_if(…)` marks a cost the card's text makes
//! a condition of playing it ("You can use this card only if you discard 2 other cards"):
//! when it can't be paid, the card can't be played (`ConditionNotMet`).

pub use crate::engine::Stage::{Stage1, Stage2};
pub use crate::engine::Type::{
    Colorless, Darkness, Dragon, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
pub use crate::engine::Whose::{Opponents, Yours};
pub use crate::engine::{Condition, Count, Each, Effect, Filter, Property, Stage, Trigger, Type, Whose};
pub use crate::game::action::ConditionKind::{Asleep, Burned, Confused, Paralyzed, Poisoned};
pub use crate::game::action::Zone::{Bench, Deck, Discard, Hand};

use crate::game::action::{ConditionKind, Zone};

/// A Pokémon's Ability: its script, and the rules for using it. Without a trigger it's
/// activated (a command); with one it fires when the trigger's event happens.
#[derive(Clone, Debug, PartialEq)]
pub struct Ability {
    /// Each Pokémon can use it only once during your turn.
    pub once_per_turn: bool,
    /// What makes it fire, for a triggered Ability.
    pub trigger: Option<Trigger>,
    /// "You may use this Ability": when it fires, the player chooses whether to use it.
    pub may: bool,
    /// "You can't use more than 1 Ability that has "…" in its name each turn": the player's
    /// limit, by this part of the name.
    pub one_per_turn_named: Option<&'static str>,
    pub script: Script,
}

impl From<Script> for Ability {
    fn from(script: Script) -> Ability {
        Ability {
            once_per_turn: false,
            trigger: None,
            may: false,
            one_per_turn_named: None,
            script,
        }
    }
}

/// "Once during your turn": each Pokémon with the Ability can use it once a turn (an evolved
/// or newly played Pokémon is a new Pokémon).
pub fn once_per_turn(script: impl Into<Script>) -> Ability {
    Ability {
        once_per_turn: true,
        ..Ability::from(script.into())
    }
}

impl Ability {
    /// "When you play this Pokémon from your hand onto your Bench": it fires on a `playBasic`
    /// of this Pokémon, never when an effect puts it onto the Bench or in the setup.
    pub fn when_played_from_hand_to_bench(mut self) -> Ability {
        self.trigger = Some(Trigger::PlayedFromHandToBench);
        self
    }

    /// "When you play this Pokémon from your hand to evolve 1 of your Pokémon": it fires on an
    /// `evolve` of this Pokémon, or when a card effect puts it from the hand onto a Pokémon
    /// (Rare Candy).
    pub fn when_played_from_hand_to_evolve(mut self) -> Ability {
        self.trigger = Some(Trigger::PlayedFromHandToEvolve);
        self
    }

    /// "You may use this Ability": a choice when it fires.
    pub fn may(mut self) -> Ability {
        self.may = true;
        self
    }

    /// "You can't use more than 1 Ability that has "`part`" in its name each turn", or "more
    /// than 1 Lunar Cycle Ability each turn" (the whole name).
    pub fn only_one_per_turn_named(mut self, part: &'static str) -> Ability {
        self.one_per_turn_named = Some(part);
        self
    }
}

/// A card's steps: the costs its text makes a condition of playing it, then the effect.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Script {
    /// What must hold to play the card or use the Ability ("if you have Solrock in play").
    pub conditions: Vec<Condition>,
    pub costs: Vec<Effect>,
    pub steps: Vec<Effect>,
}

impl Script {
    /// This script, then `next`'s steps.
    pub fn then(mut self, next: impl Into<Script>) -> Script {
        let next = next.into();
        assert!(
            next.conditions.is_empty() && next.costs.is_empty(),
            "conditions and costs come first: provided(…).only_if(…).then(…)"
        );
        self.steps.extend(next.steps);
        self
    }
}

impl From<Effect> for Script {
    fn from(step: Effect) -> Script {
        Script {
            conditions: Vec::new(),
            costs: Vec::new(),
            steps: vec![step],
        }
    }
}

impl Effect {
    pub fn then(self, next: impl Into<Script>) -> Script {
        Script::from(self).then(next)
    }

    /// The found cards are revealed to both players ("reveal it").
    pub fn reveal(self) -> Effect {
        match self {
            Effect::Search {
                from,
                filter,
                count,
                to,
                ..
            } => Effect::Search {
                from,
                filter,
                count,
                to,
                reveal: true,
            },
            step => panic!("only a search reveals what it finds, not {step:?}"),
        }
    }
}

/// A cost: the card can be played only if this can be done, and doing it is part of
/// playing the card.
pub fn only_if(cost: Effect) -> Script {
    Script::default().only_if(cost)
}

/// "If you have Solrock in play, …": the card can be played (or the Ability used) only while
/// `condition` holds (`ConditionNotMet` otherwise).
pub fn provided(condition: Condition) -> Script {
    Script {
        conditions: vec![condition],
        ..Script::default()
    }
}

impl Script {
    /// A cost after the conditions: `provided(…).only_if(cost)`.
    pub fn only_if(mut self, cost: Effect) -> Script {
        assert!(self.steps.is_empty(), "costs come before the steps");
        self.costs.push(cost);
        self
    }
}

/// "if you have Solrock in play": a Pokémon of yours (Active or Benched) with this name.
pub fn in_play_named(name: &'static str) -> Condition {
    Condition::InPlayNamed(name)
}

/// Discard `count` cards of the player's choice from `from` (the played card is already
/// pending, so these are "other" cards): a number for exactly that many, `up_to(n)` for "up
/// to n".
pub fn discard(from: Zone, count: impl Into<Count>) -> Effect {
    Effect::Discard {
        from,
        count: count.into(),
        filter: Filter::any(),
    }
}

impl From<u32> for Count {
    fn from(n: u32) -> Count {
        exactly(n)
    }
}

impl Effect {
    /// "discard a Basic Fighting Energy card": only cards that pass `filter`.
    pub fn of(self, filter: Filter) -> Effect {
        match self {
            Effect::Discard { from, count, .. } => Effect::Discard { from, count, filter },
            step => panic!("only a discard is of a kind of card, not {step:?}"),
        }
    }
}

/// Search `from` for cards that pass `filter`, and put the ones chosen into `to`.
pub fn search(from: Zone, filter: Filter, count: Count, to: Zone) -> Effect {
    Effect::Search {
        from,
        filter,
        count,
        to,
        reveal: false,
    }
}

/// "Switch your Active Pokémon with 1 of your Benched Pokémon": the player chooses which.
pub fn switch_active() -> Effect {
    Effect::SwitchActive { whose: Whose::Yours }
}

/// "Switch in 1 of your opponent's Benched Pokémon to the Active Spot": the player chooses
/// which; the opponent's old Active goes to the Bench.
pub fn switch_in_opponents_benched() -> Effect {
    Effect::SwitchActive {
        whose: Whose::Opponents,
    }
}

/// "Choose 1 of your Basic Pokémon in play. If you have a Stage 2 card in your hand that
/// evolves from that Pokémon, put that card onto the Basic Pokémon to evolve it, skipping
/// the Stage 1" (Rare Candy), with the usual evolving limits.
pub fn evolve_skipping_stage_1() -> Effect {
    Effect::EvolveSkippingStage1
}

pub fn shuffle_deck() -> Effect {
    Effect::ShuffleDeck
}

/// The player's hand (without the played card, which is pending) into their deck, then a
/// shuffle.
pub fn shuffle_hand_into_deck() -> Effect {
    Effect::ShuffleHandIntoDeck { each_player: false }
}

/// Draw `n` cards (as many as the deck has, if fewer).
pub fn draw(n: u32) -> Effect {
    Effect::Draw {
        count: n,
        instead: None,
        each_player: false,
    }
}

impl Effect {
    /// "draw `n` cards for each …", after `draw(n)`: `opponents_benched_pokemon()`,
    /// `card_discarded()`.
    pub fn for_each(self, each: Each) -> Effect {
        match self {
            Effect::Draw {
                count,
                instead: None,
                each_player: false,
            } => Effect::DrawFor { count, each },
            step => panic!("only a plain draw is for each of something, not {step:?}"),
        }
    }
}

/// "for each of your opponent's Benched Pokémon", counted as the draw happens.
pub fn opponents_benched_pokemon() -> Each {
    Each::Benched(Whose::Opponents)
}

/// "for each card you discarded in this way": the cards this card's earlier steps discarded.
pub fn card_discarded() -> Each {
    Each::Discarded
}

/// "Your opponent draws `n` cards" (as many as their deck has, if fewer).
pub fn opponent_draws(n: u32) -> Effect {
    Effect::OpponentDraws { count: n }
}

/// "Your opponent shuffles their hand and puts it on the bottom of their deck" (`Opponents`),
/// or your own hand (`Yours`).
pub fn hand_to_bottom_of_deck(whose: Whose) -> Effect {
    Effect::HandToDeckBottom { whose }
}

/// "If they put any cards on the bottom of their deck in this way": an earlier step of this
/// effect put a card into a deck.
pub fn put_any_in_deck() -> Condition {
    Condition::PutAnyInDeck
}

/// "If your opponent has `n` or fewer Prize cards remaining".
pub fn opponent_has_prizes_at_most(n: u32) -> Condition {
    Condition::PrizesAtMost {
        whose: Whose::Opponents,
        n,
    }
}

/// "Attach a Basic Psychic Energy card from your discard pile to 1 of your Benched Psychic
/// Pokémon": `attach(Discard, basic_energy().of_type(Psychic), Bench, pokemon().of_type(Psychic))`.
/// A choice of the card (by card, in pile order), then of the Pokémon (by bottom card); none
/// with one option. `to` is `Bench` ("Benched") or `Active`.
pub fn attach(from: Zone, filter: Filter, to: Zone, onto: Filter) -> Effect {
    Effect::Attach {
        from,
        filter,
        to,
        onto,
    }
}

/// "Devolve 1 of your evolved Psychic Pokémon by putting any number of Evolution cards on it
/// into your hand. (That Pokémon can't evolve this turn.)": `devolve(pokemon().of_type(Psychic))`.
/// A choice of the Pokémon, then of the card of its stack left on top (at least 1 Evolution
/// card goes).
pub fn devolve(filter: Filter) -> Effect {
    Effect::Devolve { filter }
}

/// "Draw cards until you have `n` cards in your hand."
pub fn draw_until(n: u32) -> Effect {
    Effect::DrawUntil { hand_size: n }
}

/// "During this turn, your Pokémon's attacks do `n` more damage to your opponent's Active
/// Pokémon (before applying Weakness and Resistance)."
pub fn more_damage_this_turn(n: u32) -> Effect {
    Effect::MoreDamageThisTurn { amount: n }
}

/// Test-only (M6 35): an effect no speed-up rule has classified (it does nothing).
pub fn unclassified() -> Effect {
    Effect::Unclassified
}

/// "If …, <step>": the step runs only if `condition` holds when its turn comes.
pub fn when(condition: Condition, then: Effect) -> Effect {
    Effect::When {
        condition,
        then: Box::new(then),
    }
}

/// "If you drew any cards in this way": an earlier step of this effect drew a card.
pub fn drew_any() -> Condition {
    Condition::DrewCards
}

/// "Shuffle this Pokémon and all attached cards into your deck": every card of the Pokémon
/// using the effect (its whole stack and what's attached to it) into the deck, then a shuffle.
/// It leaves play; if it was the Active, a new Active is promoted.
pub fn shuffle_this_pokemon_into_deck() -> Effect {
    Effect::ShuffleThisPokemonIntoDeck
}

/// "Your opponent's Active Pokémon is now Poisoned" (or another Special Condition).
pub fn opponents_active_is_now(condition: ConditionKind) -> Effect {
    Effect::SpecialCondition {
        whose: Whose::Opponents,
        condition,
    }
}

/// "Flip a coin.": a chance, rolled or called. `.if_heads(step)` says what heads does.
pub fn flip_a_coin() -> Effect {
    Effect::FlipCoin { heads: None }
}

impl Effect {
    /// "If heads, <step>", after `flip_a_coin()`.
    pub fn if_heads(self, step: Effect) -> Effect {
        match self {
            Effect::FlipCoin { heads: None } => Effect::FlipCoin {
                heads: Some(Box::new(step)),
            },
            step => panic!("only a coin flip has heads, not {step:?}"),
        }
    }
}

/// "If you have exactly `n` Prize cards remaining".
pub fn prizes_remaining(n: u32) -> Condition {
    Condition::PrizesRemaining(n)
}

impl Effect {
    /// "draw `n` cards instead" when `condition` holds as the draw happens.
    pub fn instead(self, n: u32, condition: Condition) -> Effect {
        match self {
            Effect::Draw {
                count, each_player, ..
            } => Effect::Draw {
                count,
                instead: Some((condition, n)),
                each_player,
            },
            step => panic!("only a draw has an instead count, not {step:?}"),
        }
    }

    /// "Each player …": the shuffle of the hand into the deck, or the draw, for both players,
    /// yours first (Judge).
    pub fn each_player(self) -> Effect {
        match self {
            Effect::ShuffleHandIntoDeck { .. } => Effect::ShuffleHandIntoDeck { each_player: true },
            Effect::Draw { count, instead, .. } => Effect::Draw {
                count,
                instead,
                each_player: true,
            },
            step => panic!("only a shuffle of the hand or a draw is for each player, not {step:?}"),
        }
    }
}

/// Between 0 and `n`. A search for cards with a property ("a Pokémon") may find none even
/// when the deck has some (the rulebook: the deck is hidden, so no one could check).
pub fn up_to(n: u32) -> Count {
    Count { min: 0, max: n }
}

/// Exactly `n` (fewer when there aren't that many): for a search of a public zone, such as
/// the discard pile ("Put a Pokémon … from your discard pile into your hand").
pub fn exactly(n: u32) -> Count {
    Count { min: n, max: n }
}

/// "Any number": as many as the player likes (and the destination has room for).
pub fn any_number() -> Count {
    Count {
        min: 0,
        max: u32::MAX,
    }
}

pub fn pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon],
        or: None,
    }
}

pub fn supporter() -> Filter {
    Filter {
        all: vec![Property::Supporter],
        or: None,
    }
}

pub fn basic_pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon, Property::Stage(Stage::Basic)],
        or: None,
    }
}

/// "an Evolution Pokémon": Stage 1 or Stage 2.
pub fn evolution_pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon, Property::Evolution],
        or: None,
    }
}

/// "a Basic Energy card".
pub fn basic_energy() -> Filter {
    Filter {
        all: vec![Property::BasicEnergy],
        or: None,
    }
}

/// "an Energy card", Basic or Special.
pub fn energy() -> Filter {
    Filter {
        all: vec![Property::Energy],
        or: None,
    }
}

impl Filter {
    /// "a Pokémon or a Basic Energy card": passes when this filter or `other` does.
    pub fn or(mut self, other: Filter) -> Filter {
        assert!(self.or.is_none(), "one .or(…) per filter");
        self.or = Some(Box::new(other));
        self
    }

    /// "with 70 HP or less": the printed HP.
    pub fn hp_at_most(mut self, hp: u32) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::HpAtMost(hp));
        self
    }

    /// "Fighting" in "a Basic Fighting Energy card" or "a Basic Fighting Pokémon": a Pokémon
    /// of that type, or an Energy that provides it.
    pub fn of_type(mut self, t: Type) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::OfType(t));
        self
    }

    /// "a Stage 1 Pokémon": `pokemon().of_stage(Stage1)` (or `Stage2`).
    pub fn of_stage(mut self, stage: Stage) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Stage(stage));
        self
    }

    /// "that doesn't have a Rule Box" (Pokémon ex, …).
    pub fn without_rule_box(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NoRuleBox);
        self
    }
}
