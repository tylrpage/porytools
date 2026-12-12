//! The words card files write their effects in. Each builds plain engine data
//! (`engine::Effect`), so a half-run effect can be cloned and held.
//!
//! A script is a list of steps run in order. `only_if(…)` marks a cost the card's text makes
//! a condition of playing it ("You can use this card only if you discard 2 other cards"):
//! when it can't be paid, the card can't be played (`ConditionNotMet`).
//!
//! This file is where a word is documented (and in one row of the card-file skill's table).
//! A word's doc comment says the card text it means, its choices (kind, options, min to max;
//! "none" when there is one option), the changes it writes, and when it would do nothing
//! (`WouldHaveNoEffect`) or can't be played (`ConditionNotMet`). A card or Ability whose
//! steps would all do nothing can't be played; an attack has no such check. The check reads
//! only what both players can see, never the deck's contents or the prizes. The general
//! rules are in `docs/engine.md`, "Card files".

pub use crate::engine::Stage::{Stage1, Stage2};
pub use crate::engine::Type::{
    Colorless, Darkness, Dragon, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
pub use crate::engine::Whose::{Opponents, Yours};
pub use crate::engine::{
    Condition, Count, CountersOn, DamageCount, Each, Effect, Filter, Flips, Lockout, Property, Stage,
    Trigger, Type, Whose,
};
pub use crate::game::action::ConditionKind::{Asleep, Burned, Confused, Paralyzed, Poisoned};
pub use crate::game::action::Zone::{Bench, Deck, Discard, Hand};

use crate::game::action::{ConditionKind, Zone};

/// A Pokémon's Ability: its script, and the rules for using it. Without a trigger it's
/// activated (a command); with one it fires when the trigger's event happens.
#[derive(Clone, Debug, PartialEq)]
pub struct Ability {
    /// Each Pokémon can use it only once during your turn (`AbilityAlreadyUsed` after).
    pub once_per_turn: bool,
    /// What makes it fire, for a triggered Ability.
    pub trigger: Option<Trigger>,
    /// "You may use this Ability": when it fires, the player chooses whether to use it.
    pub may: bool,
    /// "You can't use more than 1 Ability that has "…" in its name each turn": the player's
    /// limit, by this part of the name (`NamedAbilityUsed` after).
    pub one_per_turn_named: Option<&'static str>,
    /// It requires the Pokémon using it to Knock Out itself: what Damp takes away.
    pub knocks_out_itself: bool,
    /// Its conditions, costs and steps. The card rule applies as for a card: it can't be used
    /// when its conditions or costs fail (`ConditionNotMet`) or every step would do nothing
    /// (`WouldHaveNoEffect`).
    pub script: Script,
}

impl From<Script> for Ability {
    fn from(script: Script) -> Ability {
        Ability {
            once_per_turn: false,
            trigger: None,
            may: false,
            one_per_turn_named: None,
            knocks_out_itself: false,
            script,
        }
    }
}

/// "Once during your turn": each Pokémon with the Ability can use it once a turn (an evolved
/// or newly played Pokémon is a new Pokémon). A second use is `AbilityAlreadyUsed`. No choice,
/// no change written. A bare script converts to an Ability with no limit.
pub fn once_per_turn(script: impl Into<Script>) -> Ability {
    Ability {
        once_per_turn: true,
        ..Ability::from(script.into())
    }
}

impl Ability {
    /// "When you play this Pokémon from your hand onto your Bench": it fires on a `playBasic`
    /// of this Pokémon, never when an effect puts it onto the Bench (Precious Trolley) or in
    /// the setup. Not offered when its script would do nothing (Meowth ex's search with an
    /// empty deck).
    pub fn when_played_from_hand_to_bench(mut self) -> Ability {
        self.trigger = Some(Trigger::PlayedFromHandToBench);
        self
    }

    /// "When you play this Pokémon from your hand to evolve 1 of your Pokémon": it fires on an
    /// `evolve` of this Pokémon, or when a card effect puts it from the hand onto a Pokémon
    /// (Rare Candy, owner 2026-12-04). Not offered when its script would do nothing.
    pub fn when_played_from_hand_to_evolve(mut self) -> Ability {
        self.trigger = Some(Trigger::PlayedFromHandToEvolve);
        self
    }

    /// "You may use this Ability": a `May` choice when it fires (yes or no). Only for a
    /// triggered Ability: an activated "you may" is just the command, with no word.
    pub fn may(mut self) -> Ability {
        self.may = true;
        self
    }

    /// "You can't use more than 1 Ability that has "`part`" in its name each turn", or "more
    /// than 1 Lunar Cycle Ability each turn" (the whole name). It counts the Abilities the
    /// player used this turn by the names of the cards that used them (the
    /// `ability_uses_this_turn` query), so two Lunatone in play still give one Lunar Cycle a
    /// turn (owner 2026-12-02). Using another is `NamedAbilityUsed`.
    pub fn only_one_per_turn_named(mut self, part: &'static str) -> Ability {
        self.one_per_turn_named = Some(part);
        self
    }

    /// The Ability requires the Pokémon using it to Knock Out itself: a mark that Damp
    /// (`no_knock_out_itself_abilities()`) reads, nothing more. No choice, no change; the
    /// Knock Out itself isn't a step yet (no card file in play needs it).
    pub fn knocks_out_itself(mut self) -> Ability {
        self.knocks_out_itself = true;
        self
    }
}

/// A card's steps: the costs its text makes a condition of playing it, then the effect.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Script {
    /// What must hold to play the card or use the Ability ("if you have Solrock in play").
    pub conditions: Vec<Condition>,
    /// Costs, paid before the steps (`only_if`).
    pub costs: Vec<Effect>,
    /// The effect, run in order.
    pub steps: Vec<Effect>,
    /// An attack's own damage rules (`does_nothing_unless`,
    /// `not_affected_by_weakness_or_resistance`, `not_affected_by_effects_on_opponents_active`):
    /// none for any other script.
    pub rules: AttackRules,
}

/// An attack's own damage rules (`docs/engine.md`, "Knock Outs, prizes and attacks"): what its
/// text changes about whether it does anything and about the damage order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AttackRules {
    /// "If …, this attack does nothing": checked before any damage or text.
    pub unless: Option<Condition>,
    /// "This attack's damage isn't affected by Weakness or Resistance": skips steps 3–4.
    pub no_weakness_or_resistance: bool,
    /// "This attack's damage isn't affected by any effects on your opponent's Active
    /// Pokémon": skips step 5.
    pub no_effects_on_defending: bool,
}

impl AttackRules {
    /// Both rules together (a script's `then`): a flag set on either, the one condition.
    fn and(self, other: AttackRules) -> AttackRules {
        assert!(
            self.unless.is_none() || other.unless.is_none(),
            "one \"this attack does nothing\" condition per attack"
        );
        AttackRules {
            unless: self.unless.or(other.unless),
            no_weakness_or_resistance: self.no_weakness_or_resistance || other.no_weakness_or_resistance,
            no_effects_on_defending: self.no_effects_on_defending || other.no_effects_on_defending,
        }
    }
}

impl Script {
    /// This script, then `next`'s steps ("…. Then, …"). It writes nothing itself. `next` must
    /// have no conditions or costs: they come first.
    pub fn then(mut self, next: impl Into<Script>) -> Script {
        let next = next.into();
        assert!(
            next.conditions.is_empty() && next.costs.is_empty(),
            "conditions and costs come first: provided(…).only_if(…).then(…)"
        );
        self.steps.extend(next.steps);
        self.rules = self.rules.and(next.rules);
        self
    }

    /// Its "During this turn, …" effects (`during_this_turn`), wherever they sit: a step, or
    /// inside a mode, a coin flip's heads or a condition, in script order. A `duringThisTurn`
    /// mark names one by its place in this list.
    pub fn during_this_turn(&self) -> Vec<&crate::engine::ContinuousEffect> {
        fn walk<'e>(steps: &'e [Effect], out: &mut Vec<&'e crate::engine::ContinuousEffect>) {
            for step in steps {
                match step {
                    Effect::ThisTurn(effect) => out.push(effect),
                    Effect::When { then, .. } => walk(std::slice::from_ref(then), out),
                    Effect::FlipCoin { heads: Some(heads) } => walk(std::slice::from_ref(heads), out),
                    Effect::Modes(modes) => modes.iter().for_each(|mode| walk(mode, out)),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.steps, &mut out);
        out
    }
}

impl From<Effect> for Script {
    fn from(step: Effect) -> Script {
        Script {
            conditions: Vec::new(),
            costs: Vec::new(),
            steps: vec![step],
            rules: AttackRules::default(),
        }
    }
}

impl Effect {
    /// This step, then `next`: starts a script.
    pub fn then(self, next: impl Into<Script>) -> Script {
        Script::from(self).then(next)
    }

    /// "Reveal it": the cards a search of the deck finds are seen by both players (`fromDeck`
    /// with `seen: all`). A search of a public zone needs none. It adds no choice and doesn't
    /// change when the search would do nothing. Only a `search` takes it.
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

/// A cost: "You can use this card only if you discard 2 other cards from your hand". The
/// card can be played only if the cost can be paid (`ConditionNotMet` otherwise), and paying
/// it is part of playing the card. Only a `discard` from the hand can be a cost so far. Its
/// choices and changes are the step's own.
pub fn only_if(cost: Effect) -> Script {
    Script::default().only_if(cost)
}

/// "If you have Solrock in play, …": the card can be played (or the Ability used) only while
/// `condition` holds (`ConditionNotMet` otherwise). It goes before the costs:
/// `provided(…).only_if(cost).then(…)`. No choice, no change. Not a step: `when` is the
/// condition inside a step.
pub fn provided(condition: Condition) -> Script {
    Script {
        conditions: vec![condition],
        ..Script::default()
    }
}

impl Script {
    /// A cost after the conditions: `provided(…).only_if(cost)`. It goes before the steps.
    pub fn only_if(mut self, cost: Effect) -> Script {
        assert!(self.steps.is_empty(), "costs come before the steps");
        self.costs.push(cost);
        self
    }
}

/// "if you have Solrock in play": a Pokémon of yours (Active or Benched) whose top card has
/// this name. For `provided` or `when`. A `when` never counts it as unable to hold, since an
/// earlier step may change the table.
pub fn in_play_named(name: &'static str) -> Condition {
    Condition::InPlayNamed { name, bench: false }
}

/// "If Festival Grounds is in play": a Stadium with this name is in play, either player's.
/// For `provided`, `when`, or a continuous effect's `.when(…)`.
pub fn stadium_in_play(name: &'static str) -> Condition {
    Condition::StadiumInPlay(name)
}

impl Condition {
    /// "if you have Lunatone on your Bench", on `in_play_named`: only a Benched Pokémon with
    /// that name counts, not the Active. Added by Solrock ASC-106. Only `in_play_named` takes
    /// it.
    pub fn on_bench(self) -> Condition {
        match self {
            Condition::InPlayNamed { name, .. } => Condition::InPlayNamed { name, bench: true },
            c => panic!("only in_play_named is on the Bench, not {c:?}"),
        }
    }
}

/// "Discard 2 other cards from your hand", "Discard up to 2 …": `count` cards of the player's
/// choice from `from` (the played card is already pending, so these are "other" cards). A
/// number is exactly that many, `up_to(n)` is "up to n". Only from the hand so far.
///
/// Choice: `Discard`, the cards of the hand that pass the filter, min to max from the count
/// (at most as many as pass; `up_to` is at least 1 in a Trainer or an Ability, 0 in an attack:
/// `up_to`). None when exactly the minimum pass: they are all discarded (Gwynn with one
/// Pokémon without a Rule Box discards it). In an attack, no card chosen writes nothing.
/// Writes one `move` to the discard pile.
///
/// It would do nothing when fewer cards pass the filter than the count's minimum, or none do.
/// As a cost (`only_if`) it can't be paid then (`ConditionNotMet`). An attack's discard takes
/// what it can.
pub fn discard(from: Zone, count: impl Into<Count>) -> Effect {
    Effect::Discard {
        from,
        count: count.into(),
        filter: Filter::any(),
    }
}

/// A bare number is `exactly(n)`.
impl From<u32> for Count {
    fn from(n: u32) -> Count {
        exactly(n)
    }
}

impl Effect {
    /// "discard a Basic Fighting Energy card from your hand": only cards that pass `filter`
    /// are options. A `discard` or a `switch_active` takes it. The discard's choice, changes
    /// and when it does nothing are as `discard`'s, with the filter; the switch's as
    /// `switch_active`'s.
    pub fn of(self, filter: Filter) -> Effect {
        match self {
            Effect::Discard { from, count, .. } => Effect::Discard { from, count, filter },
            Effect::SwitchActive { whose, active, .. } => Effect::SwitchActive {
                whose,
                filter,
                active,
            },
            step => panic!("only a discard or a switch is of a kind of card, not {step:?}"),
        }
    }

    /// "switch their Active Water Pokémon with …": a `switch_active` only while the Active's
    /// top card passes `filter`. Its choice and changes are `switch_active`'s; it would do
    /// nothing while the Active doesn't pass (Surfing Beach).
    pub fn of_active(self, filter: Filter) -> Effect {
        match self {
            Effect::SwitchActive {
                whose, filter: bench, ..
            } => Effect::SwitchActive {
                whose,
                filter: bench,
                active: filter,
            },
            step => panic!("only a switch has an Active of a kind, not {step:?}"),
        }
    }
}

/// "Search your deck for a Pokémon, … and put it into your hand", or "Put a Pokémon … from
/// your discard pile into your hand": cards that pass `filter` from `from` (the deck or the
/// discard pile) into `to` (from the deck: `Hand` or `Bench`; from the discard pile: `Hand` or
/// `Deck`). Add `.reveal()` for "reveal it", and `shuffle_deck()` after a deck search or a
/// put into the deck ("Then, shuffle your deck"). One search per kind of card for "a Basic
/// Pokémon, a Stage 1 Pokémon, and a Stage 2 Pokémon" (Dawn, Hilda).
///
/// Of the deck: writes `lookAtDeck` (the player sees their deck), then asks a `Search` choice
/// among what it found, one option per copy by print, min to max from the count (at most the
/// free Bench spaces for `Bench`: Buddy-Buddy Poffin with 4 Benched Pokémon offers 1). Finding
/// nothing is always allowed with `up_to`: the deck is hidden, so a search for cards with a
/// property can fail. With nothing found there is no choice. Writes one `fromDeck`. When the
/// session doesn't know the deck's pool, it first asks the `Prizes` chance (`docs/engine.md`,
/// "Unknown prizes"). It would do nothing when the deck has no card or `to` has no room, never
/// from what the deck holds (Poké Pad plays with no Pokémon left in it). A deck the session
/// doesn't know (the opponent's in a player-view record) is `EngineError::Unsupported`.
///
/// Of the discard pile (public): a `Search` choice among the cards themselves, in pile order,
/// min to max from the count (`up_to`: at least 1 in a Trainer or an Ability, so Sacred Ash
/// with one Pokémon there takes it with no choice; 0 in an attack). None when exactly the
/// minimum pass (`exactly(n)` takes them all). No card chosen (an attack's) writes nothing. Writes one `move` into the hand or one
/// `toDeck` into the deck's pool, and no `lookAtDeck`. It would do nothing when no card in the
/// pile passes the filter, or `to` has no room. Night Stretcher (owner 2026-11-29): any
/// Pokémon counts, it takes a card when one passes, so it can't be played without one.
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
///
/// Choice: `Benched`, the Benched Pokémon (by bottom card), exactly 1; none when there is
/// only one. Writes one `switch`; the fold clears the old Active's Special Conditions. It is
/// not the turn's retreat. It would do nothing with an empty Bench or no Active Pokémon (an
/// attack's switch with an empty Bench does nothing, with no check). `.of(filter)` limits it
/// to Benched Pokémon whose top card passes ("1 of your Benched Darkness Pokémon, except any
/// Pecharunt ex"): only those are options, and it would do nothing with none.
pub fn switch_active() -> Effect {
    Effect::SwitchActive {
        whose: Whose::Yours,
        filter: any_card(),
        active: any_card(),
    }
}

/// "Choose 1: • … • …": the card's modes, each a script of steps only (no conditions or
/// costs: they come before the `choose_one`), in printed order.
///
/// Choice: `Mode`, one option per mode offered (`Pick::Count`, its index here), exactly 1;
/// none when only one is offered, which then just runs. A mode is offered when its steps'
/// conditions hold and not every one of them would do nothing, from what both players can see
/// (the card rule on effects that would do nothing). Writes only what the chosen mode's steps
/// write. It would do nothing (`WouldHaveNoEffect`) when every mode would; it can't be played
/// (`ConditionNotMet`) when no mode's conditions hold. The solver's facts read every mode, each
/// as its own effects. Added by Kieran PRE-113.
pub fn choose_one<M: Into<Script>>(modes: impl IntoIterator<Item = M>) -> Effect {
    let modes: Vec<Vec<Effect>> = modes
        .into_iter()
        .map(|mode| {
            let mode = mode.into();
            assert!(
                mode.conditions.is_empty() && mode.costs.is_empty(),
                "a mode is steps only: conditions and costs come before choose_one"
            );
            mode.steps
        })
        .collect();
    assert!(modes.len() >= 2, "choose_one needs at least 2 modes");
    Effect::Modes(modes)
}

/// "During this turn, …" followed by a continuous effect (a modifier or a restriction):
/// `during_this_turn(damage_done(30).to(opponents_active().that(pokemon().ex())))` is "During
/// this turn, attacks used by your Pokémon do 30 more damage to your opponent's Active Pokémon
/// ex". In force for the player for the rest of the turn (`Source::ThisTurn`,
/// `continuous::this_turn`), read by its kind's queries like any continuous effect, when it is
/// a step a played Trainer always runs. Inside a mode, a condition or a coin flip it isn't
/// applied yet (`cards::support`): an offered goal that reads its value leaves the card
/// unsupported. No choice; it writes nothing and never does nothing. Added by Kieran PRE-113;
/// applied from Briar PRE-100.
pub fn during_this_turn(effect: ContinuousEffect) -> Effect {
    Effect::ThisTurn(Box::new(ContinuousEffect {
        source: Source::ThisTurn,
        ..effect
    }))
}

/// "Switch in 1 of your opponent's Benched Pokémon to the Active Spot": the player chooses
/// which; the opponent's old Active goes to the Bench.
///
/// Choice: `OpponentsBenched`, the opponent's Benched Pokémon, exactly 1; none when there is
/// only one. Writes one `switch` on the opponent's side. It would do nothing when the
/// opponent has no Benched Pokémon, so it is never legal against the passive opponent; it is
/// still listed in `legal_commands` with that verdict (owner, 2026-11-29).
pub fn switch_in_opponents_benched() -> Effect {
    Effect::SwitchActive {
        whose: Whose::Opponents,
        filter: any_card(),
        active: any_card(),
    }
}

/// "Choose 1 of your Basic Pokémon in play. If you have a Stage 2 card in your hand that
/// evolves from that Pokémon, put that card onto the Basic Pokémon to evolve it, skipping
/// the Stage 1" (Rare Candy), with the usual evolving limits.
///
/// Choices: an `InPlay` choice of 1 Basic Pokémon (by bottom card; none with one option),
/// then an `Evolution` choice of 1 Stage 2 card from the hand that evolves from it through a
/// Stage 1 of that name in `cards.json` (one option per print; none with one). The options
/// are only Basics that pass the evolving timing rules (`FirstTurn`, `PutIntoPlayThisTurn`,
/// `EvolvedThisTurn`, shared with `Evolve`) and have such a Stage 2 in hand. Writes one `move`
/// onto its stack. The Pokémon counts as evolved this turn (`last_evolved_turn`), keeps its
/// Energy, Tools and damage, and recovers from Special Conditions. With no such Basic and
/// Stage 2 the card can't be played (`ConditionNotMet`, read from the player's own view, hand
/// included); it never gives `WouldHaveNoEffect`.
pub fn evolve_skipping_stage_1() -> Effect {
    Effect::EvolveSkippingStage1
}

/// "Choose up to 2 Pokémon Tools attached to Pokémon (yours or your opponent's) and discard
/// them" (`discard_tools_in_play(up_to(2))`). Choice: `Discard`, options every Tool attached
/// to a Pokémon in play (yours first, each side's Active first), min to max of `count`
/// (capped at the Tools there are; `up_to` is at least 1 in a Trainer). Changes: one `move` of the chosen Tools to the discard
/// pile (each its owner's). Would do nothing with no Tool in play.
pub fn discard_tools_in_play(count: Count) -> Effect {
    Effect::DiscardTools { count }
}

/// "Then, shuffle your deck." Writes one `shuffle`. No choice. On its own it isn't an effect:
/// it never makes a card playable, so the shuffle after a search adds nothing to when the
/// card would do nothing.
pub fn shuffle_deck() -> Effect {
    Effect::ShuffleDeck
}

/// "Shuffle your hand into your deck": the player's hand (without the played card, which is
/// pending) into their deck, then a shuffle. `.each_player()` for "Each player shuffles their
/// hand into their deck" (Judge).
///
/// No choice. Writes one `toDeck` of the hand (into the deck's pool), then `shuffle`; with an
/// empty hand just the `shuffle`. It would do nothing with no other card in hand (with
/// `.each_player()`, and no card in the opponent's hand either).
pub fn shuffle_hand_into_deck() -> Effect {
    Effect::ShuffleHandIntoDeck { each_player: false }
}

/// "Draw `n` cards" (as many as the deck has, if fewer). Add `.instead(m, condition)` for
/// "draw m cards instead", `.for_each(…)` for "draw n cards for each …", `.each_player()` for
/// "each player draws".
///
/// A chance (`Cards`), rolled or called; no chance when the deck is empty. From the player's
/// own deck with the contents unknown, the odds are over only the cards drawn
/// (`docs/engine.md`, "Draws from an unknown deck"). It would do nothing with an empty deck
/// (public): Lillie's Determination does nothing only with no other card in hand and an empty
/// deck (owner, 2026-11-28).
pub fn draw(n: u32) -> Effect {
    Effect::Draw {
        count: n,
        instead: None,
        each_player: false,
    }
}

impl Effect {
    /// "draw `n` cards for each …", after `draw(n)`: `opponents_benched_pokemon()`,
    /// `card_discarded()`. Draws n times the count, as many as the deck has. A chance as
    /// `draw`'s. It would do nothing with an empty deck, or with nothing to count: an empty
    /// Bench for `opponents_benched_pokemon()`, no earlier discard that can take a card for
    /// `card_discarded()`. Only a plain `draw` takes it.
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

/// "for each of your opponent's Benched Pokémon" (Morty's Conviction), counted as the draw
/// happens. For `for_each`.
pub fn opponents_benched_pokemon() -> Each {
    Each::Benched(Whose::Opponents)
}

/// "for each card you discarded in this way" (Gwynn): the cards this card's earlier steps
/// moved to the player's discard pile (the played card moves there only at the end). For
/// `for_each`.
pub fn card_discarded() -> Each {
    Each::Discarded
}

/// "Your opponent draws `n` cards" (as many as their deck has, if fewer). No choice; the
/// draw is the opponent's, as in `.each_player()` on a draw. It would do nothing when the
/// opponent's deck is empty.
pub fn opponent_draws(n: u32) -> Effect {
    Effect::OpponentDraws { count: n }
}

/// "Your opponent shuffles their hand and puts it on the bottom of their deck" (`Opponents`),
/// or your own hand (`Yours`). No choice. Writes one `toDeck` to the bottom, listing the
/// cards in hand order (they are shuffled, so no one knows it). It would do nothing when that
/// hand is empty. It is not a `shuffle` of the deck.
pub fn hand_to_bottom_of_deck(whose: Whose) -> Effect {
    Effect::HandToDeckBottom { whose }
}

/// "If they put any cards on the bottom of their deck in this way" (Special Red Card): holds
/// when an earlier step of this effect wrote a `toDeck` with a card in it. For `when`, which
/// would do nothing when every earlier step does nothing.
pub fn put_any_in_deck() -> Condition {
    Condition::PutAnyInDeck
}

/// "If your opponent has `n` or fewer Prize cards remaining" (Special Red Card, with
/// `provided`: the card can't be played otherwise, `ConditionNotMet`). The prize count is
/// public. No choice, no change.
pub fn opponent_has_prizes_at_most(n: u32) -> Condition {
    Condition::PrizesAtMost {
        whose: Whose::Opponents,
        n,
    }
}

/// "Attach a Basic Psychic Energy card from your discard pile to 1 of your Benched Psychic
/// Pokémon": `attach(Discard, basic_energy().of_type(Psychic), Bench, pokemon().of_type(Psychic))`.
///
/// Choices: a `Search` choice of the card (by card, in pile order; exactly 1; none with one),
/// then a choice of the Pokémon in `to` whose top card passes `onto` (by bottom card; exactly
/// 1; none with one): `Benched` for `Bench`, `InPlay` otherwise. `to` is `Bench` ("Benched")
/// or `Active`. Writes one `move` onto the Pokémon. It is not the turn's Energy attachment.
/// It would do nothing when no card in the pile passes `filter` or no Pokémon passes `onto`.
/// Only from the discard pile so far.
pub fn attach(from: Zone, filter: Filter, to: Zone, onto: Filter) -> Effect {
    Effect::Attach {
        from,
        filter,
        to,
        onto,
    }
}

/// "Move a Basic Energy from 1 of your Pokémon to another of your Pokémon":
/// `move_between_your_pokemon(basic_energy())`.
///
/// Choices: an `Attached` choice of a card attached to the player's Pokémon that passes
/// `filter` (by card, the Active's first; exactly 1; none with one), then an `InPlay` choice of
/// another of their Pokémon (by bottom card, the Active first; exactly 1; none with one).
/// Writes one `move` onto that Pokémon. It is not the turn's Energy attachment. It would do
/// nothing (`WouldHaveNoEffect`) when no attached card passes `filter` or the player has
/// fewer than 2 Pokémon in play. Added by Energy Switch.
pub fn move_between_your_pokemon(filter: Filter) -> Effect {
    Effect::MoveAttached { filter }
}

/// "Devolve 1 of your evolved Psychic Pokémon by putting any number of Evolution cards on it
/// into your hand. (That Pokémon can't evolve this turn.)": `devolve(pokemon().of_type(Psychic))`.
///
/// Choices: an `InPlay` choice of an evolved Pokémon (2 or more cards) whose top card passes
/// `filter` (by bottom card, the Active first; exactly 1; none with one), then a `Devolve`
/// choice of the card of its stack left on top (every card below the top, top first; exactly
/// 1; none with one), so at least 1 Evolution card goes. Writes one `move` of the cards above
/// it into the hand. The fold clears its Special Conditions (devolving, owner 2026-12-04), and
/// it can't evolve again this turn (`DevolvedThisTurn`, the `devolved_this_turn` query). It
/// would do nothing when no Pokémon passes.
pub fn devolve(filter: Filter) -> Effect {
    Effect::Devolve { filter }
}

/// "Draw cards until you have `n` cards in your hand": `n` less the hand (the card being
/// played isn't in it), as many as the deck has. A chance as `draw`'s. It would do nothing
/// with an empty deck or `n` other cards already in hand. Added for the test-only kit
/// (M6 35, owner 2026-12-03). The solver counts it as a draw for outs and as reading the
/// hand's size.
pub fn draw_until(n: u32) -> Effect {
    Effect::DrawUntil { hand_size: n }
}

/// "During this turn, your Pokémon's attacks do `n` more damage to your opponent's Active
/// Pokémon (before applying Weakness and Resistance)." Premium Power Pro's shape without its
/// type. Nothing happens as it runs and it never does nothing. Step 2 of the damage order
/// adds `n` for each `playCard` this turn by the player whose card file has the step,
/// before Weakness and Resistance, only to an attack that does damage; several stack. Added
/// for the test-only kit (M6 35, owner 2026-12-03).
pub fn more_damage_this_turn(n: u32) -> Effect {
    Effect::MoreDamageThisTurn { amount: n }
}

/// "This Pokémon also does `n` damage to itself." Self-damage (`docs/engine.md`, "Knock Outs,
/// prizes and attacks"): a step of the attack's text, so after its damage to the opponent. No
/// Weakness, Resistance or effects on the Defending Pokémon; a prevention on the attacker that
/// covers its own attacks (`prevent_all_damage_from_attacks`) stops it. No choice; writes one
/// `damage` change on the attacker (none when it comes to 0); the check ladder after the attack
/// Knocks it Out with the Defending Pokémon. Added by Hariyama MEG-73.
pub fn self_damage(n: u32) -> Effect {
    Effect::SelfDamage { amount: n }
}

/// "Put `n` damage counters on …": damage counters placed by an effect (`docs/engine.md`,
/// "Knock Outs, prizes and attacks"), on `on`: `on_opponents_active()`, or
/// `on_opponents_benched_in_any_way()` ("on your opponent's Benched Pokémon in any way you
/// like"). They skip the whole damage order (no Weakness, Resistance, damage modifiers or
/// "prevent all damage"); in an attack, "prevent all effects of attacks" (Mist Energy) on a
/// Pokémon stops the counters on it. A Pokémon they bring to its HP is Knocked Out once the
/// action has resolved, and in a Trainer or an Ability the turn goes on.
///
/// The opponent's Active: no choice. Their Bench in any way you like: one `InPlay` choice,
/// each Benched Pokémon listed once per counter, min = max = `n` (an answer is how many go on
/// each; their order doesn't matter); no choice with one Benched Pokémon, nothing with none.
/// Writes one `counters` change per Pokémon that gets any. Would do nothing with no Pokémon
/// there. Added by Flutter Mane PRE-43 (Hex Hurl).
pub fn damage_counters(n: u32, on: CountersOn) -> Effect {
    Effect::Counters {
        per: n,
        count: None,
        on,
    }
}

/// "Place `per` damage counters on … for each …": `damage_counters`, `per` × the count read as
/// the step runs. The count is one of `damage_for_each`'s that needs no coin flip
/// (`cards_in_your_hand()`, `prize_cards_your_opponent_took()`); coin heads panics. Added by
/// Alakazam MEG-56 (Powerful Hand).
pub fn damage_counters_for_each(per: u32, count: DamageCount, on: CountersOn) -> Effect {
    assert!(
        !matches!(count, DamageCount::Heads(_)),
        "damage counters for coin heads: not a word yet"
    );
    Effect::Counters {
        per,
        count: Some(count),
        on,
    }
}

/// "on your opponent's Active Pokémon", for `damage_counters`.
pub fn on_opponents_active() -> CountersOn {
    CountersOn::OpponentsActive
}

/// "on the Attacking Pokémon", for `damage_counters` in a `when_damaged_by_an_attack`
/// trigger: the Pokémon (by bottom card) that used the latest attack, wherever it is now; no
/// change when it's no longer in play. Added by Spiky Energy JTG-159.
pub fn on_attacking_pokemon() -> CountersOn {
    CountersOn::AttackingPokemon
}

/// "on your opponent's Benched Pokémon in any way you like", for `damage_counters`.
pub fn on_opponents_benched_in_any_way() -> CountersOn {
    CountersOn::OpponentsBenched
}

/// "During your next turn, this Pokémon can't use `attack`." A lockout (`docs/engine.md`,
/// "Lockouts"): nothing happens as the attack runs and it writes no change; on its user's next
/// turn the Lockouts query reads it from the attack in the history, and using that attack is
/// `AttackLockedOut` while the Pokémon has stayed in the Active Spot, neither evolving nor
/// devolving. Only as a step the attack always runs (not under a condition or a coin flip).
/// Added by Riolu ASC-112 and Mega Lucario ex ASC-113.
pub fn this_pokemon_cant_use_next_turn(attack: &'static str) -> Effect {
    Effect::Lockout(Lockout::ThisPokemonCantUse(attack))
}

/// "During your next turn, this Pokémon can't attack." A lockout, read as
/// `this_pokemon_cant_use_next_turn` is, for every attack of the Pokémon: `AttackLockedOut`
/// on its user's next turn while it has stayed in the Active Spot, neither evolving nor
/// devolving. Only as a step the attack always runs. Added by Latias ex SSP-76.
pub fn this_pokemon_cant_attack_next_turn() -> Effect {
    Effect::Lockout(Lockout::ThisPokemonCantAttack)
}

/// "During your opponent's next turn, the Defending Pokémon can't attack." A lockout, read as
/// `this_pokemon_cant_use_next_turn` is: on the opponent's next turn, their Active that was the
/// Defending Pokémon and has stayed in the Active Spot, neither evolving nor devolving, can't
/// attack (`AttackLockedOut`). Added for M6b 05 (no real card file yet).
pub fn defending_cant_attack_next_turn() -> Effect {
    Effect::Lockout(Lockout::DefendingCantAttack)
}

/// "During your opponent's next turn, the Defending Pokémon can't retreat." As
/// `defending_cant_attack_next_turn`; retreating is `RetreatLockedOut` (switching by an effect
/// is still legal). Added by the test-only Clinging Test Pokémon.
pub fn defending_cant_retreat_next_turn() -> Effect {
    Effect::Lockout(Lockout::DefendingCantRetreat)
}

/// "During your opponent's next turn, they can't play any Item cards from their hand." A
/// lockout on the player: on the opponent's next turn, playing an Item card (a Trainer whose
/// kind is Item; Pokémon Tools aren't Items) is `ItemsLockedOut`. Added by the test-only
/// Clinging Test Pokémon.
pub fn opponent_cant_play_items_next_turn() -> Effect {
    Effect::Lockout(Lockout::OpponentCantPlayItems)
}

/// Test-only (M6 35): an effect no speed-up rule has classified. It does nothing, and no
/// speed-up rule lists it as safe. No real card file may use it.
pub fn unclassified() -> Effect {
    Effect::Unclassified
}

/// "If …, `step`": the step runs only if `condition` holds when its turn comes. No choice or
/// change of its own. It would do nothing when the public table shows the condition can't
/// hold (`drew_any` with an empty deck; `put_any_in_deck` when every earlier step does
/// nothing), or the step would do nothing.
pub fn when(condition: Condition, then: Effect) -> Effect {
    Effect::When {
        condition,
        then: Box::new(then),
    }
}

/// "If you drew any cards in this way": holds when an earlier step of this effect wrote a
/// draw of at least 1 card. Never with an empty deck. For `when`.
pub fn drew_any() -> Condition {
    Condition::DrewCards
}

/// "Shuffle this Pokémon and all attached cards into your deck": every card of the Pokémon
/// using the effect (its whole stack and what's attached to it) into the deck, then a shuffle.
/// It leaves play; if it was the Active, a new Active is promoted.
///
/// No choice. Writes one `toDeck` (into the deck's pool) of its stack and attached cards, then
/// `shuffle`. Only in an Ability: elsewhere it is `EngineError::Unsupported`. It never does
/// nothing. Dudunsparce's Run Away Draw with an empty Bench leaves its player with no Pokémon,
/// and they lose (owner, 2026-11-29).
pub fn shuffle_this_pokemon_into_deck() -> Effect {
    Effect::ShuffleThisPokemonIntoDeck
}

/// "Your opponent's Active Pokémon is now Poisoned" (or Burned, Asleep, Confused, Paralyzed).
/// No choice. Writes one `condition` change with `add`; the fold makes Asleep, Confused and
/// Paralyzed replace each other, and Poisoned and Burned stack with them. It does nothing with
/// no Active Pokémon.
pub fn opponents_active_is_now(condition: ConditionKind) -> Effect {
    Effect::SpecialCondition {
        whose: Whose::Opponents,
        condition,
    }
}

/// "Your Active Pokémon is now Poisoned" ("the new Active Pokémon is now Poisoned", after a
/// switch), or another Special Condition: as `opponents_active_is_now`, on the player's own
/// Active. Added by Pecharunt ex SFA-39.
pub fn your_active_is_now(condition: ConditionKind) -> Effect {
    Effect::SpecialCondition {
        whose: Whose::Yours,
        condition,
    }
}

/// "If you do", after a switch: holds when an earlier step of this effect switched the
/// player's Active. For `when`; such a `when` would do nothing when every earlier step would.
/// No choice, no change. Added by Pecharunt ex SFA-39.
pub fn you_switched() -> Condition {
    Condition::Switched
}

/// "if this Pokémon is in the Active Spot": the Pokémon using the Ability is the player's
/// Active. For `provided` (`ConditionNotMet` otherwise). No choice, no change. Added by Mega
/// Kangaskhan ex MEG-104.
pub fn this_pokemon_is_active() -> Condition {
    Condition::ThisPokemonActive
}

/// An attack's damage other than a flat number (`docs/engine.md`, "Non-flat damage"): `per`
/// damage for each of `count`, read against the printed damage's sign. "60×" ("This attack
/// does 60 damage for each …") is `per` × the count; "10+" ("… does 20 more damage for each
/// …", "If heads, … 20 more damage") the printed damage + `per` × the count; "150-" ("… 20
/// less damage for each …") the printed damage − `per` × the count, not below 0. That is
/// step 1 of the damage order; the rest (effects on the attacker, Weakness, Resistance,
/// effects on the Defending Pokémon, prevention) applies to it. It places the attack's damage
/// itself, so it is the attack's first step (side effects after it); an attack with printed
/// flat damage can't take it, and an attack with any other printed damage is supported only
/// with it (`AttackUnsupported` otherwise). The count is an argument: `coin_heads(n)`,
/// `heads_until_tails()`, `prize_cards_your_opponent_took()`, `cards_in_your_hand()`; another count is a new
/// `DamageCount` arm.
///
/// No choice. A count of heads flips its coins first (a `CoinFlip` chance each, rolled or
/// called; one `coinFlip` change each), then writes one `damage` change on the opponent's
/// Active (none when it comes to 0). Added by Riolu PRE-50, Pecharunt ex SFA-39 and Mega
/// Kangaskhan ex MEG-104.
pub fn damage_for_each(per: u32, count: DamageCount) -> Effect {
    Effect::AttackDamage { per, count }
}

/// "If you don't have Lunatone on your Bench, this attack does nothing.": an attack whose
/// `condition` doesn't hold when it is used (after Confusion's flip, before any damage or
/// text) does nothing: no damage, its text doesn't run, and the turn still ends (the check
/// ladder, then the end of the turn). The attack stays legal either way. It starts the
/// attack's script: `does_nothing_unless(c).then(…)`. No choice; the attack writes no change
/// when it does nothing. Added by Solrock ASC-106.
pub fn does_nothing_unless(condition: Condition) -> Script {
    Script {
        rules: AttackRules {
            unless: Some(condition),
            ..AttackRules::default()
        },
        ..Script::default()
    }
}

/// "This attack's damage isn't affected by Weakness or Resistance.": the damage order skips
/// steps 3 and 4 for this attack's damage (the rest applies). On an attack's script, or alone
/// for an attack with no other text. No choice, no change of its own. Added by Solrock
/// ASC-106.
pub fn not_affected_by_weakness_or_resistance() -> Script {
    Script::default().not_affected_by_weakness_or_resistance()
}

/// "This attack's damage isn't affected by any effects on your opponent's Active Pokémon.":
/// steps 5 and 6 of the damage order leave out every effect on the Defending Pokémon itself
/// (its Ability, its attached cards), prevention included; effects from elsewhere (the
/// Stadium, another Pokémon's Ability), Weakness and Resistance still apply (`docs/engine.md`,
/// "Modifiers"; compendium 2095). On an attack's script, or alone. No choice, no change of its
/// own. Added by the test-only Piercing Test Pokémon.
pub fn not_affected_by_effects_on_opponents_active() -> Script {
    Script::default().not_affected_by_effects_on_opponents_active()
}

impl Script {
    /// `not_affected_by_weakness_or_resistance()` on an attack's script.
    pub fn not_affected_by_weakness_or_resistance(mut self) -> Script {
        self.rules.no_weakness_or_resistance = true;
        self
    }

    /// `not_affected_by_effects_on_opponents_active()` on an attack's script.
    pub fn not_affected_by_effects_on_opponents_active(mut self) -> Script {
        self.rules.no_effects_on_defending = true;
        self
    }
}

/// "Flip `n` coins. … for each heads" ("Flip a coin. If heads, …": 1), for `damage_for_each`.
pub fn coin_heads(n: u32) -> DamageCount {
    DamageCount::Heads(Flips::Coins(n))
}

/// "Flip a coin until you get tails. … for each heads", for `damage_for_each`.
pub fn heads_until_tails() -> DamageCount {
    DamageCount::Heads(Flips::UntilTails)
}

/// "for each Prize card your opponent has taken" (6 less their Prize cards remaining, public),
/// for `damage_for_each`.
pub fn prize_cards_your_opponent_took() -> DamageCount {
    DamageCount::PrizesTaken(Whose::Opponents)
}

/// "for each card in your hand" (as the step runs; public), for `damage_for_each` and
/// `damage_counters_for_each`.
pub fn cards_in_your_hand() -> DamageCount {
    DamageCount::CardsInHand(Whose::Yours)
}

/// "Flip a coin.": a chance (`CoinFlip`), rolled or called. `.if_heads(step)` says what heads
/// does. Writes one `coinFlip` change, then the step on heads. It never does nothing. In an
/// attack, a flip that changes the damage comes before the damage and a flip for a side
/// effect after it (`docs/engine.md`, "Card files").
pub fn flip_a_coin() -> Effect {
    Effect::FlipCoin { heads: None }
}

impl Effect {
    /// "If heads, `step`", after `flip_a_coin()`: the step runs on heads. Only a coin flip
    /// takes it.
    pub fn if_heads(self, step: Effect) -> Effect {
        match self {
            Effect::FlipCoin { heads: None } => Effect::FlipCoin {
                heads: Some(Box::new(step)),
            },
            step => panic!("only a coin flip has heads, not {step:?}"),
        }
    }
}

/// "If you have exactly `n` Prize cards remaining": your prize count is public. For `instead`
/// or `when`. Never counted as unable to hold.
pub fn prizes_remaining(n: u32) -> Condition {
    Condition::PrizesRemaining {
        whose: Whose::Yours,
        n,
    }
}

/// "if your opponent has exactly `n` Prize cards remaining" (Briar, with `provided`: the card
/// can't be played otherwise, `ConditionNotMet`). The prize count is public. No choice, no
/// change.
pub fn opponent_has_prizes(n: u32) -> Condition {
    Condition::PrizesRemaining {
        whose: Whose::Opponents,
        n,
    }
}

/// "if any of your Pokémon were Knocked Out during your opponent's last turn" (Unfair Stamp,
/// with `provided`: `ConditionNotMet` otherwise), in any way, but not in Pokémon Checkup
/// between turns (`queries::knocked_out_last_turn`). The history is public. No choice, no
/// change.
pub fn knocked_out_during_opponents_last_turn() -> Condition {
    Condition::KnockedOutLastTurn
}

impl Effect {
    /// "draw `n` cards instead" when `condition` holds as the draw happens
    /// (`prizes_remaining(6)`, Lillie's Determination). Only a draw takes it. Choices, changes
    /// and when it does nothing are as `draw`'s.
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
    /// yours first (Judge). Your hand then the opponent's go into their decks, each with its
    /// `shuffle`; then your draw (a chance), then theirs (unknown cards from the passive
    /// opponent's deck, a chance from one with a known deck). It does nothing only when neither
    /// player has a card to shuffle in, or neither deck has a card to draw. Only a shuffle of
    /// the hand or a draw takes it.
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

/// "A" or "up to n": at most `n`. In a Trainer or an Ability it takes at least 1 when there is
/// one, wherever the cards come from (the discard pile, in play, the hand); in an attack it may
/// take 0 (TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/; owner
/// 2026-12-07: Tool Scrapper discards at least 1 Tool, Aura Jab may attach none). A search of
/// the deck may still find none: the deck is hidden, so a search for cards with a property
/// ("a Pokémon") can fail even when the deck has some (the rulebook).
pub fn up_to(n: u32) -> Count {
    Count::new(1, n, true)
}

/// Exactly `n` (fewer when there aren't that many): for a search of a public zone, such as
/// the discard pile ("Put a Pokémon … from your discard pile into your hand"). Also what a
/// bare number means. The player must take that many when they can, in an attack too.
pub fn exactly(n: u32) -> Count {
    Count::new(n, n, false)
}

/// "Any number": min 0, max as many as the player likes (and the destination has room for:
/// Precious Trolley puts up to the free Bench spaces). It may take 0 anywhere (the 2026-02-19
/// ruling above).
pub fn any_number() -> Count {
    Count::new(0, u32::MAX, false)
}

/// "a Pokémon": a Pokémon card. Every property of a filter must hold.
pub fn pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon],
        or: None,
    }
}

/// "a Supporter": a Supporter card.
pub fn supporter() -> Filter {
    Filter {
        all: vec![Property::Supporter],
        or: None,
    }
}

/// "a card": any card. A search for any card must take one when the deck has cards (owner,
/// 2026-12-07, `docs/rulings.md` "Playing a card"), so its count is `exactly`, never `up_to`.
pub fn any_card() -> Filter {
    Filter {
        all: Vec::new(),
        or: None,
    }
}

/// "an Item card".
pub fn item() -> Filter {
    Filter {
        all: vec![Property::Item],
        or: None,
    }
}

/// "a Pokémon Tool card".
pub fn pokemon_tool() -> Filter {
    Filter {
        all: vec![Property::Tool],
        or: None,
    }
}

/// "a Stadium card".
pub fn stadium_card() -> Filter {
    Filter {
        all: vec![Property::Stadium],
        or: None,
    }
}

/// "a Basic Pokémon": a Pokémon card of the Basic stage.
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
    /// "a Pokémon or a Basic Energy card": passes when this filter or `other` does. One `.or`
    /// per filter, and a property added after it panics as ambiguous.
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

    /// "a Stage 1 Pokémon": `pokemon().of_stage(Stage1)` (or `Stage2`; `basic_pokemon()` is
    /// the Basic stage).
    pub fn of_stage(mut self, stage: Stage) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Stage(stage));
        self
    }

    /// "that doesn't have a Rule Box" (Pokémon ex, Mega Evolution Pokémon ex, …).
    pub fn without_rule_box(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NoRuleBox);
        self
    }

    /// "Lillie's Pokémon" (`pokemon().of_trainer("Lillie's")`): a Pokémon whose name starts
    /// with that trainer's name and a space ("Lillie's Clefairy ex").
    pub fn of_trainer(mut self, trainer: &'static str) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Trainers(trainer));
        self
    }

    /// "except any Pecharunt ex": not a card with this name.
    pub fn except_named(mut self, name: &'static str) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NotNamed(name));
        self
    }

    /// "Tera Pokémon": a Pokémon card with the Tera tag.
    pub fn tera(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Tera);
        self
    }

    /// "Ancient Pokémon": a Pokémon card with the Ancient tag (an Ancient Trainer card, such as
    /// Ancient Booster Energy Capsule, isn't one).
    pub fn ancient(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Ancient);
        self
    }

    /// "Pokémon ex": a Pokémon card with the ex tag (a Mega Evolution Pokémon ex is one too).
    pub fn ex(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Ex);
        self
    }
}

// ---- continuous effects -------------------------------------------------------------------
//
// A Tool's (`tool: …`), Stadium's (`stadium: …`), Special Energy's (`energy: …, continuous:
// …`) or Ability's (a Pokémon's `continuous: …`) continuous effects are modifiers and
// restrictions (`docs/engine.md`, "Continuous effects"): one, or a `vec![…]`. Each word below
// makes one for "the Pokémon this card is attached to" / "this Pokémon" (the holder); `.to(…)`
// names other targets, `.when_holder(…)` and `.while_holder(…)` a condition. They have no
// choices and write no changes: the queries of their kind read them each time. Attack cost,
// Retreat Cost and the restrictions are applied from M6b, HP from M8 01, the damage order's
// kinds from M8 02, Prize cards from M8 03.

pub use crate::engine::continuous::Source;
pub use crate::engine::{
    Amount, ContinuousEffect, ContinuousKind, CostChange, InPlay, KnockedOutBy, ModifierKind, Prevented,
    Prizes, Restriction, Role, Target,
};

fn continuous(kind: ContinuousKind) -> ContinuousEffect {
    ContinuousEffect {
        // The `card!` macro sets it from where the card file declares the effect.
        source: Source::Attached,
        target: holder(),
        condition: None,
        holder_is: None,
        when: None,
        kind,
    }
}

fn modifier(kind: ModifierKind) -> ContinuousEffect {
    continuous(ContinuousKind::Modifier(kind))
}

fn restriction(kind: Restriction) -> ContinuousEffect {
    continuous(ContinuousKind::Restriction(kind))
}

/// "Attacks used by … cost {C} more" (`more(&[Colorless])`), "cost {C} less" (`less(…)`), or
/// a set (`set(&[…])`): the target's attack costs. A set wins over additions and reductions;
/// additions come before reductions; a reduction takes {C} unless it names a type, and with
/// nothing left of its type it does nothing.
pub fn attack_cost(change: CostChange) -> ContinuousEffect {
    modifier(ModifierKind::AttackCost(change))
}

/// "The Retreat Cost of … is {C}{C} less" (`less(&[Colorless, Colorless])`), "{C} more", or
/// "has no Retreat Cost" (`set(&[])`): the target's Retreat Cost, combined as attack costs.
pub fn retreat_cost(change: CostChange) -> ContinuousEffect {
    modifier(ModifierKind::RetreatCost(change))
}

/// Symbols added to a cost.
pub fn more(symbols: &[Type]) -> CostChange {
    CostChange::More(symbols.to_vec())
}

/// Symbols taken off a cost.
pub fn less(symbols: &[Type]) -> CostChange {
    CostChange::Less(symbols.to_vec())
}

/// What a cost now is ("has no Retreat Cost": `set(&[])`).
pub fn set(symbols: &[Type]) -> CostChange {
    CostChange::Set(symbols.to_vec())
}

/// "Attacks used by this Pokémon do 30 more damage" (`damage_done(30)`, −30 for less): damage
/// step 2. With `.to(opponents_active()…)`, the holder's attacks to that Pokémon (Brave
/// Bangle).
pub fn damage_done(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::DamageDone(Amount::By(by)))
}

/// "This Pokémon takes 30 less damage from attacks" (`damage_taken(-30)`): damage step 5.
pub fn damage_taken(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::DamageTaken(Amount::By(by)))
}

/// "Prevent all damage done to this Pokémon by attacks from your opponent's Pokémon": damage
/// step 6. Not the Pokémon's own self-damage.
pub fn prevent_damage_from_attacks() -> ContinuousEffect {
    modifier(ModifierKind::Prevent(Prevented::AttackDamage))
}

/// "Prevent all damage done to this Pokémon by attacks": damage step 6, from any attack, its
/// own self-damage too. Added by the test-only Guard Test Tool.
pub fn prevent_all_damage_from_attacks() -> ContinuousEffect {
    modifier(ModifierKind::Prevent(Prevented::AllAttackDamage))
}

/// "Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon this
/// card is attached to. (Existing effects are not removed. Damage is not an effect.)": an
/// attack's Special Condition on the target does nothing, and a lockout on the Defending
/// Pokémon doesn't start when the target was protected as the attack was used.
pub fn prevent_effects_of_attacks() -> ContinuousEffect {
    modifier(ModifierKind::Prevent(Prevented::AttackEffects))
}

/// "this Pokémon may use an attack it has twice" (Festival Lead): after its first attack and
/// the check ladder (the opponent promotes after a Knock Out), the turn goes on and it may
/// attack again, any of its attacks, while it's still the Active; a won game ends it. No
/// choice, no change.
pub fn attack_twice() -> ContinuousEffect {
    modifier(ModifierKind::SecondAttack)
}

/// "gets +20 HP" (`hp(20)`): what Knock Outs read (M8 01).
pub fn hp(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::Hp(Amount::By(by)))
}

/// "The Weakness of … is now {P}" (`weakness(Some(Psychic))`), or "has no Weakness"
/// (`weakness(None)`): damage step 3 reads it (the first in force, if several).
pub fn weakness(now: Option<Type>) -> ContinuousEffect {
    modifier(ModifierKind::Weakness(now))
}

/// "has no Resistance" (`resistance(None)`), or a Resistance it now has: damage step 4.
pub fn resistance(now: Option<Type>) -> ContinuousEffect {
    modifier(ModifierKind::Resistance(now))
}

/// "your opponent takes 1 more Prize card" (`prize_cards(1)`, −1 for "1 fewer") for Knocking
/// Out the target, in any way unless `.if_knocked_out_by(…)` says how. Read at the Knock Out
/// from the Pokémon as it was (`continuous::prizes_owed`): the changes add up, not below 0.
/// With `during_this_turn`, "take 1 more Prize card" (Briar). No choice, no change.
pub fn prize_cards(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::PrizeCards(Prizes {
        amount: Amount::By(by),
        when: KnockedOutBy::Any,
    }))
}

/// "Knocked Out by damage from an attack from your opponent's Pokémon": the Knock Out comes
/// right after an attack of the opponent's whose damage hit the Pokémon (not damage counters
/// its text placed, not Checkup, not an Ability; `queries::knocked_out_by_attack_damage`).
/// For `.if_knocked_out_by(…)`; `.used_by(filter)` for "an attack used by your Tera Pokémon".
pub fn attack_damage() -> KnockedOutBy {
    KnockedOutBy::AttackDamage { attacker: None }
}

impl KnockedOutBy {
    /// "… from an attack used by your Tera Pokémon": `attack_damage().used_by(pokemon().tera())`,
    /// the attacking Pokémon's top card as it attacked passes the filter.
    pub fn used_by(self, filter: Filter) -> KnockedOutBy {
        match self {
            KnockedOutBy::AttackDamage { .. } => KnockedOutBy::AttackDamage {
                attacker: Some(filter),
            },
            other => panic!("only attack_damage() has an attacker, not {other:?}"),
        }
    }
}

/// The holder: "the Pokémon this card is attached to", "this Pokémon" (the default).
pub fn holder() -> Target {
    Target {
        role: Role::Holder,
        filter: None,
        is: None,
    }
}

/// "your Pokémon": each of the source owner's Pokémon in play.
pub fn your_pokemon() -> Target {
    Target {
        role: Role::YourPokemon,
        filter: None,
        is: None,
    }
}

/// "your opponent's Active Pokémon".
pub fn opponents_active() -> Target {
    Target {
        role: Role::OpponentsActive,
        filter: None,
        is: None,
    }
}

/// "each Pokémon in play (both yours and your opponent's)".
pub fn each_pokemon_in_play() -> Target {
    Target {
        role: Role::EachPokemonInPlay,
        filter: None,
        is: None,
    }
}

/// "your opponent": the player, for a restriction on what they can play.
pub fn your_opponent() -> Target {
    Target {
        role: Role::Opponent,
        filter: None,
        is: None,
    }
}

/// "is in the Active Spot".
pub fn in_the_active_spot() -> InPlay {
    InPlay::Active
}

/// "has a Pokémon Tool attached".
pub fn has_a_tool_attached() -> InPlay {
    InPlay::ToolAttached
}

/// "has any Energy attached".
pub fn has_energy_attached() -> InPlay {
    InPlay::EnergyAttached
}

/// "has no Abilities": the target's Abilities are removed (`AbilitiesRemoved` for its
/// `UseAbility`, and its Ability's continuous effects stop). Ability removal is worked out
/// first: a remover works unless a remover that works removes it; two that would remove each
/// other stop the session with `Unsupported`.
pub fn no_abilities() -> ContinuousEffect {
    restriction(Restriction::NoAbilities { except: None })
}

/// "has no Abilities, except for Midnight Fluttering": as `no_abilities()`, sparing the
/// Ability of that name.
pub fn no_abilities_except(name: &'static str) -> ContinuousEffect {
    restriction(Restriction::NoAbilities { except: Some(name) })
}

/// "lose any Ability that requires the Pokémon using it to Knock Out itself" (Damp): removes
/// only Abilities marked `.knocks_out_itself()` (`KnockOutAbilityLost`), worked out with the
/// other removers.
pub fn no_knock_out_itself_abilities() -> ContinuousEffect {
    restriction(Restriction::NoKnockOutItselfAbilities)
}

/// "can't play any ACE SPEC cards from their hand", with `.to(your_opponent())`: playing an ACE
/// SPEC card is `AceSpecRestricted`.
pub fn cant_play_ace_spec() -> ContinuousEffect {
    restriction(Restriction::NoAceSpec)
}

/// "recovers from all Special Conditions and can't be affected by any Special Conditions": the
/// target loses its Special Conditions as soon as the effect applies (in the action that made
/// it apply: the Stadium played, an Energy attached), and a Special Condition put on it does
/// nothing.
pub fn no_special_conditions() -> ContinuousEffect {
    restriction(Restriction::NoSpecialConditions)
}

impl Target {
    /// Only the targets whose top card passes the filter ("each Tera Pokémon in play":
    /// `each_pokemon_in_play().that(pokemon().tera())`).
    pub fn that(mut self, filter: Filter) -> Target {
        self.filter = Some(filter);
        self
    }

    /// Only the targets that are so in play ("Each Pokémon that has any Energy attached":
    /// `each_pokemon_in_play().that_is(has_energy_attached())`).
    pub fn that_is(mut self, is: InPlay) -> Target {
        self.is = Some(is);
        self
    }
}

impl ContinuousEffect {
    /// Whom it applies to, when not the holder.
    pub fn to(mut self, target: Target) -> ContinuousEffect {
        self.target = target;
        self
    }

    /// Only while the Pokémon the source is on (its top card) passes the filter ("If the
    /// Pokémon this card is attached to has no Rule Box", "The {G} Pokémon this card is
    /// attached to"). A Stadium's never holds: it's on no Pokémon.
    pub fn when_holder(mut self, filter: Filter) -> ContinuousEffect {
        self.condition = Some(filter);
        self
    }

    /// Only while the Pokémon the source is on is so in play ("As long as this Pokémon is in
    /// the Active Spot": `.while_holder(in_the_active_spot())`; "If this Pokémon has a Pokémon
    /// Tool attached": `.while_holder(has_a_tool_attached())`). A Stadium's never holds.
    pub fn while_holder(mut self, is: InPlay) -> ContinuousEffect {
        self.holder_is = Some(is);
        self
    }

    /// Only while the condition holds for the source's owner and holder ("If Festival Grounds
    /// is in play": `.when(stadium_in_play("Festival Grounds"))`). A Stadium's never holds.
    pub fn when(mut self, condition: Condition) -> ContinuousEffect {
        self.when = Some(condition);
        self
    }

    /// On a Prize-card modifier: only when the target was Knocked Out so ("If the … Pokémon this
    /// card is attached to is Knocked Out by damage from an attack from your opponent's
    /// Pokémon": `.if_knocked_out_by(attack_damage())`). Panics on any other modifier.
    pub fn if_knocked_out_by(mut self, when: KnockedOutBy) -> ContinuousEffect {
        match &mut self.kind {
            ContinuousKind::Modifier(ModifierKind::PrizeCards(prizes)) => prizes.when = when,
            other => panic!("only prize_cards(…) has a Knock Out condition, not {other:?}"),
        }
        self
    }

    /// The attack's own cost text ("This attack costs {C} less …"), on a Pokémon's card file:
    /// its source is that attack, so it changes only that attack's cost, for the Pokémon
    /// using it.
    pub fn of_attack(mut self, attack: &'static str) -> ContinuousEffect {
        self.source = Source::Attack(attack);
        self
    }
}

impl From<ContinuousEffect> for Vec<ContinuousEffect> {
    fn from(e: ContinuousEffect) -> Vec<ContinuousEffect> {
        vec![e]
    }
}

/// A Special Energy's "As long as this card is attached to a Pokémon, it provides {G}
/// Energy": one unit of the type while attached (`docs/engine.md`, "Provides"). It pays
/// attack and Retreat Costs and counts for Energy attached of that type; Colorless counts
/// for no type. No choices, no changes: it's a value the engine reads, never stored.
pub fn provides(t: Type) -> crate::cards::Provides {
    crate::cards::Provides {
        units: vec![crate::cards::Unit(vec![t])],
        when: None,
    }
}

impl crate::cards::Provides {
    /// One more unit, of type `t` ("provides {C}{C}").
    pub fn and(mut self, t: Type) -> Self {
        self.units.push(crate::cards::Unit(vec![t]));
        self
    }

    /// Only while the Pokémon it's attached to (its top card) passes the filter ("If this
    /// card is attached to a Basic Pokémon, …"); otherwise an earlier `provides` of the card
    /// applies, or nothing.
    pub fn when(mut self, holder: Filter) -> Self {
        self.when = Some(holder);
        self
    }
}

/// A Special Energy's attach trigger, "When you attach this card from your hand to a Pokémon,
/// …" (`docs/engine.md`, "Attach trigger"): its script runs inside the `attachEnergy` action,
/// right after the move, and only there: an Energy attached by an effect (Wondrous Patch)
/// never fires it. Its choices pause inside the action. It isn't a card played, so there is no
/// "would do nothing" check: the attachment is legal whatever the script does, and a step that
/// can do nothing (a draw from an empty deck) does nothing. A card file writes it as
/// `when_attached_from_hand: script`, or `onto(filter, script)`.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachTrigger {
    /// "to a Psychic Pokémon": it fires only when the Pokémon's top card passes; none, onto
    /// any Pokémon.
    pub onto: Option<Filter>,
    pub script: Script,
}

impl From<Script> for AttachTrigger {
    fn from(script: Script) -> AttachTrigger {
        AttachTrigger { onto: None, script }
    }
}

impl From<Effect> for AttachTrigger {
    fn from(step: Effect) -> AttachTrigger {
        Script::from(step).into()
    }
}

/// "When you attach this card from your hand to a Psychic Pokémon, …": the attach trigger
/// fires only when the Pokémon it's attached to (its top card) passes `filter`; attached to
/// another, nothing happens (no choice, no change beyond the attachment).
pub fn onto(filter: Filter, script: impl Into<Script>) -> AttachTrigger {
    AttachTrigger {
        onto: Some(filter),
        script: script.into(),
    }
}

/// A Tool's or Special Energy's "If the Pokémon this card is attached to is in the Active Spot
/// and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked
/// Out), …" (`docs/engine.md`, "Triggers"): it fires after an `attack` action whose `damage`
/// change (more than 0) hit the Pokémon it's attached to while that Pokémon was its owner's
/// Active, before the check ladder (so a Knock Out by that damage still fires it). Its
/// controller is the card's owner; it resolves as triggers do, as one `trigger` action of the
/// card holding its script's changes, the turn player's triggers first, an order choice for
/// several at once. Damage prevented or reduced to 0, self-damage, damage counters and damage
/// to a Benched Pokémon fire nothing. Skipped, writing nothing, when what both players can see
/// shows its script would do nothing (as an attach trigger). A card file writes it as
/// `when_damaged_by_an_attack: script`, or `if_holder(filter, script)`. Added by Spiky Energy
/// JTG-159.
#[derive(Clone, Debug, PartialEq)]
pub struct DamagedTrigger {
    /// "If the Darkness Pokémon this card is attached to …": it fires only when the Pokémon's
    /// top card passes; none, on any Pokémon.
    pub holder: Option<Filter>,
    pub script: Script,
}

impl From<Script> for DamagedTrigger {
    fn from(script: Script) -> DamagedTrigger {
        DamagedTrigger { holder: None, script }
    }
}

impl From<Effect> for DamagedTrigger {
    fn from(step: Effect) -> DamagedTrigger {
        Script::from(step).into()
    }
}

/// "If the Darkness Pokémon this card is attached to …": a `when_damaged_by_an_attack`
/// trigger that fires only when the Pokémon's top card passes `filter`. Added by Punk Helmet
/// PFL-92.
pub fn if_holder(filter: Filter, script: impl Into<Script>) -> DamagedTrigger {
    DamagedTrigger {
        holder: Some(filter),
        script: script.into(),
    }
}
