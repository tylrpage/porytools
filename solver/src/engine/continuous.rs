//! Continuous effects (`docs/engine.md`, "Continuous effects, Provides, restrictions,
//! lockouts"): the one declaration a card file states each in, and the queries that collect
//! the ones that apply. Never stored: worked out from the board each time.

use crate::cards::{self, CardEffect};
use crate::game::state::Pokemon;
use crate::game::{Id, Player};

use super::{Condition, Filter, Reason, Session, Type};

/// One continuous effect (`docs/engine.md`, "One declaration"): where it comes from, whom it
/// applies to, when, and its kind, a modifier (it changes a value) or a restriction (it makes
/// commands illegal).
#[derive(Clone, Debug, PartialEq)]
pub struct ContinuousEffect {
    pub source: Source,
    pub target: Target,
    /// What must hold of the Pokémon the source is on (its top card): Brave Bangle's "If the
    /// Pokémon this card is attached to has no Rule Box". A Stadium has no such Pokémon, so a
    /// condition there never holds.
    pub condition: Option<Filter>,
    /// What must hold of that Pokémon in play: Flutter Mane's "As long as this Pokémon is in
    /// the Active Spot", Genesect's "If this Pokémon has a Pokémon Tool attached". Never holds
    /// for a Stadium.
    pub holder_is: Option<InPlay>,
    /// What must hold on the board, read for the source's owner and holder: Festival Lead's
    /// "If Festival Grounds is in play". Never holds for a source with no holder (a Stadium).
    pub when: Option<Condition>,
    pub kind: ContinuousKind,
}

/// A continuous effect's kind.
#[derive(Clone, Debug, PartialEq)]
pub enum ContinuousKind {
    Modifier(ModifierKind),
    Restriction(Restriction),
}

/// What a restriction stops (`docs/engine.md`, "Restrictions"). Each gives commands it makes
/// illegal a reason of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restriction {
    /// The target Pokémon has no Abilities, except one of this name ("except for Midnight
    /// Fluttering"): `Reason::AbilitiesRemoved`. Worked out first (`ability_removal`).
    NoAbilities { except: Option<&'static str> },
    /// The target Pokémon loses any Ability that requires it to Knock Out itself (Damp; the
    /// card file marks such an Ability, `Ability::knocks_out_itself`):
    /// `Reason::KnockOutAbilityLost`.
    NoKnockOutItselfAbilities,
    /// The target player can't play ACE SPEC cards from their hand: `Reason::AceSpecRestricted`.
    NoAceSpec,
    /// The target Pokémon recovers from all Special Conditions and can't be affected by any
    /// (Festival Grounds): no command reason, the conditions are gone.
    NoSpecialConditions,
}

/// Something about a Pokémon in play beyond its top card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InPlay {
    /// In the Active Spot.
    Active,
    /// Has a Pokémon Tool attached.
    ToolAttached,
    /// Has any Energy attached.
    EnergyAttached,
}

/// Where a continuous effect comes from. The `card!` macro sets it from where the card file
/// declares it (`tool:`/`energy:` attached, `stadium:` the Stadium, a Pokémon's `continuous:`
/// its Ability), except a modifier marked as its attack's own (`.of_attack(…)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A Tool or Special Energy attached to a Pokémon in play (the holder).
    Attached,
    /// The Ability of a Pokémon in play (the holder). It applies while the Pokémon has the
    /// Ability (`ability_removal`).
    Ability,
    /// The Stadium in play. "Your" is its owner's.
    Stadium,
    /// The attack of this name, on its own cost ("this attack costs {C} less for each…").
    Attack(&'static str),
    /// A step of a card played this turn ("During this turn, …", `Effect::ThisTurn`): in
    /// force for the player until the turn ends, with no holder (`this_turn`). Only a step the
    /// card always runs (not under a condition, a coin flip or a mode).
    ThisTurn,
}

/// Whom a continuous effect applies to: Pokémon (or a player) by role, relative to the
/// source's owner (the holder's, or the Stadium's), and of those, the ones whose top card
/// passes the filter and that are as `is` says in play.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub role: Role,
    pub filter: Option<Filter>,
    pub is: Option<InPlay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The Pokémon the source is on ("the Pokémon this card is attached to", "this Pokémon").
    Holder,
    /// Each of the source owner's Pokémon in play.
    YourPokemon,
    /// The opponent's Active Pokémon.
    OpponentsActive,
    /// Each Pokémon in play, both players' ("each Tera Pokémon in play (both yours and your
    /// opponent's)").
    EachPokemonInPlay,
    /// The source owner's opponent, the player ("your opponent can't play …").
    Opponent,
}

/// What a modifier changes. Attack cost and Retreat Cost apply from M6b, HP from M8 01, the
/// damage order's kinds from M8 02 (`docs/engine.md`, the damage order; `damage`), Prize cards
/// from M8 03 (`prizes_owed`).
#[derive(Clone, Debug, PartialEq)]
pub enum ModifierKind {
    AttackCost(CostChange),
    RetreatCost(CostChange),
    /// Damage done by attacks (damage step 2): with the holder as target, by its attacks; with
    /// another target, by the holder's attacks to it (Brave Bangle: the opponent's Active ex).
    DamageDone(Amount),
    /// Damage done to the target by attacks (damage step 5).
    DamageTaken(Amount),
    /// What attacks can't do to the target (damage step 6, or no effects).
    Prevent(Prevented),
    /// The target's HP (`hp`): what Knock Outs read (M8 01).
    Hp(Amount),
    /// The target's Weakness is now this type, or with none, it has no Weakness (damage step 3).
    Weakness(Option<Type>),
    /// The target's Resistance is now this type, or with none, it has none (damage step 4).
    Resistance(Option<Type>),
    /// Prize cards the opponent takes for Knocking Out the target (`prizes_owed`).
    PrizeCards(Prizes),
    /// The target may use an attack it has twice a turn (Festival Lead): after its first
    /// attack and the check ladder, the turn goes on with a second (`second_attack`).
    SecondAttack,
}

/// A Prize-card modifier: the change to the Prize cards the target gives up, when it was
/// Knocked Out as `when` says.
#[derive(Clone, Debug, PartialEq)]
pub struct Prizes {
    pub amount: Amount,
    pub when: KnockedOutBy,
}

/// How a Pokémon was Knocked Out, for a Prize-card modifier's condition.
#[derive(Clone, Debug, PartialEq)]
pub enum KnockedOutBy {
    /// In any way.
    Any,
    /// "Knocked Out by damage from an attack from your opponent's Pokémon"
    /// (`queries::knocked_out_by_attack_damage`, the attack its owner's opponent's), "used by
    /// your Tera Pokémon" with a filter on the attacker's top card as it attacked.
    AttackDamage { attacker: Option<Filter> },
}

/// The value a modifier changes, without its amount: what card support reads
/// (`cards::support`, ADR 0006).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    AttackCost,
    RetreatCost,
    DamageDone,
    DamageTaken,
    Prevent,
    Hp,
    Weakness,
    Resistance,
    PrizeCards,
    SecondAttack,
}

impl ModifierKind {
    pub fn value(&self) -> ValueKind {
        match self {
            ModifierKind::AttackCost(_) => ValueKind::AttackCost,
            ModifierKind::RetreatCost(_) => ValueKind::RetreatCost,
            ModifierKind::DamageDone(_) => ValueKind::DamageDone,
            ModifierKind::DamageTaken(_) => ValueKind::DamageTaken,
            ModifierKind::Prevent(_) => ValueKind::Prevent,
            ModifierKind::Hp(_) => ValueKind::Hp,
            ModifierKind::Weakness(_) => ValueKind::Weakness,
            ModifierKind::Resistance(_) => ValueKind::Resistance,
            ModifierKind::PrizeCards(_) => ValueKind::PrizeCards,
            ModifierKind::SecondAttack => ValueKind::SecondAttack,
        }
    }
}

impl ValueKind {
    /// Whether the engine applies modifiers of this kind yet: costs from M6b, HP from M8 01, the
    /// damage order's kinds from M8 02, Prize cards from M8 03 (every kind now).
    pub fn applied(self) -> bool {
        match self {
            ValueKind::AttackCost
            | ValueKind::RetreatCost
            | ValueKind::Hp
            | ValueKind::DamageDone
            | ValueKind::DamageTaken
            | ValueKind::Prevent
            | ValueKind::Weakness
            | ValueKind::Resistance
            | ValueKind::PrizeCards
            | ValueKind::SecondAttack => true,
        }
    }
}

/// A change to a cost: a set ("has no Retreat Cost", the symbols it's now), or symbols added
/// or taken away.
#[derive(Clone, Debug, PartialEq)]
pub enum CostChange {
    Set(Vec<Type>),
    More(Vec<Type>),
    Less(Vec<Type>),
}

/// A change to a number: set to a value, or changed by one (+/−).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Set(u32),
    By(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prevented {
    /// "Prevent all damage done to this Pokémon by attacks from your opponent's Pokémon."
    AttackDamage,
    /// "Prevent all damage done to this Pokémon by attacks": any attack's, its own self-damage
    /// too.
    AllAttackDamage,
    /// "Prevent all effects of attacks used by your opponent's Pokémon done to this Pokémon."
    AttackEffects,
}

/// Where a continuous effect sits in play, for working out whom it applies to.
struct Placed<'s> {
    effect: &'s ContinuousEffect,
    owner: Player,
    /// The Pokémon the source is on (its bottom card), none for the Stadium.
    holder: Option<Id>,
}

/// Every continuous effect in play, with its owner and holder: the Stadium's, then each
/// Pokémon's (its Ability's and its attacks' own, then its attached cards'), both players,
/// then this turn's (`this_turn`). An Ability's effects count whether or not the Ability was
/// removed (`in_play` leaves those out).
fn placed(s: &Session) -> Vec<Placed<'static>> {
    let defined = |id: Id| s.card(id).and_then(|c| cards::of(&c.id));
    let mut out = Vec::new();
    for &id in &s.state.stadium {
        let (Some(def), Some(info)) = (defined(id), s.state.cards.get(&id)) else {
            continue;
        };
        out.extend(def.continuous.iter().map(|effect| Placed {
            effect,
            owner: info.owner,
            holder: None,
        }));
    }
    for (owner, pk) in pokemon(s) {
        let top = pk.stack.last().copied();
        for id in top.into_iter().chain(pk.attached.iter().copied()) {
            let Some(def) = defined(id) else { continue };
            // A Pokémon card's effects count only as its top card; an attached card's only
            // when it's a Tool or an Energy.
            let fits = match def.effect {
                CardEffect::Pokemon(_) => Some(id) == top,
                CardEffect::Tool | CardEffect::Energy(_) => Some(id) != top,
                _ => false,
            };
            if fits {
                out.extend(def.continuous.iter().map(|effect| Placed {
                    effect,
                    owner,
                    holder: Some(pk.stack[0]),
                }));
            }
        }
    }
    out.extend(this_turn(s));
    out
}

/// The `what` of the `choose` change that marks a "During this turn, …" effect in force: its
/// `value` is the effect's place in the played card's `Script::during_this_turn`.
pub(crate) const DURING_THIS_TURN: &str = "duringThisTurn";

/// The "During this turn, …" effects in force (`Source::ThisTurn`): each effect a `playCard`
/// of this turn marks in force (a `duringThisTurn` change, written as its step ran: the mode
/// chosen, the coin flip's heads, the condition as it was checked), owned by that player, with
/// no holder. The same for every card.
fn this_turn(s: &Session) -> Vec<Placed<'static>> {
    let mut out = Vec::new();
    for step in s
        .state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == s.state.turn)
    {
        let crate::game::action::ActionKind::PlayCard { player, card } = step.action.kind else {
            continue;
        };
        let Some(script) = s.card(card).and_then(|c| cards::of(&c.id)?.effect.script()) else {
            continue;
        };
        let effects = script.during_this_turn();
        out.extend(
            step.action
                .changes
                .iter()
                .filter_map(|change| match &change.kind {
                    crate::game::action::ChangeKind::Choose { what, value } if what == DURING_THIS_TURN => {
                        let effect = *effects.get(value.parse::<usize>().ok()?)?;
                        Some(Placed {
                            effect,
                            owner: player,
                            holder: None,
                        })
                    }
                    _ => None,
                }),
        );
    }
    out
}

/// Every continuous effect that works now: those of `placed`, less the effects of Abilities
/// that were removed (a cycle of removers removes nothing here: a session stops at it, see
/// `ability_removal`).
fn in_play(s: &Session) -> Vec<Placed<'static>> {
    let all = placed(s);
    let removed = removal(s, &all).unwrap_or_default();
    if removed.is_empty() {
        return all;
    }
    all.into_iter()
        .filter(|p| {
            !(p.effect.source == Source::Ability
                && p.holder.is_some_and(|h| removed.iter().any(|r| r.0 == h)))
        })
        .collect()
}

/// Both players' Pokémon in play, with their owner.
fn pokemon<'s>(s: &'s Session) -> impl Iterator<Item = (Player, &'s Pokemon)> {
    (0..2u8).flat_map(move |p| {
        let me = &s.state.players[p as usize];
        me.active.iter().chain(&me.bench).map(move |pk| (p, pk))
    })
}

fn find<'s>(s: &'s Session, bottom: Id) -> Option<(Player, &'s Pokemon)> {
    pokemon(s).find(|(_, pk)| pk.stack[0] == bottom)
}

/// Whether the Pokémon (by its bottom card) is as `is` says in play.
fn is(s: &Session, bottom: Id, is: InPlay) -> bool {
    let Some((owner, pk)) = find(s, bottom) else {
        return false;
    };
    let attached = |test: fn(&crate::card_data::Card) -> bool| {
        pk.attached
            .iter()
            .filter(|&&id| !pk.stack.contains(&id))
            .any(|&id| s.card(id).is_some_and(test))
    };
    match is {
        InPlay::Active => s.state.players[owner as usize]
            .active
            .as_ref()
            .is_some_and(|a| a.stack[0] == bottom),
        InPlay::ToolAttached => attached(crate::card_data::Card::is_tool),
        InPlay::EnergyAttached => attached(|c| c.kind == crate::card_data::Kind::Energy),
    }
}

/// Whether the placed effect's condition on its holder holds (always, with none; never for a
/// Stadium with one).
fn holder_holds(s: &Session, placed: &Placed) -> bool {
    let e = placed.effect;
    let top = |bottom: Id| find(s, bottom).and_then(|(_, pk)| s.card(*pk.stack.last()?));
    let card_ok = e.condition.as_ref().is_none_or(|condition| {
        placed
            .holder
            .and_then(top)
            .is_some_and(|card| condition.passes(card))
    });
    let in_play_ok = e
        .holder_is
        .is_none_or(|want| placed.holder.is_some_and(|h| is(s, h, want)));
    let board_ok = e
        .when
        .is_none_or(|condition| placed.holder.is_some_and(|h| condition.holds(s, placed.owner, h)));
    card_ok && in_play_ok && board_ok
}

/// Whether the placed effect applies to `target` (by its bottom card), owned by `whose`.
fn applies(s: &Session, placed: &Placed, whose: Player, target: Id) -> bool {
    let e = placed.effect;
    if !holder_holds(s, placed) {
        return false;
    }
    let top = |bottom: Id| find(s, bottom).and_then(|(_, pk)| s.card(*pk.stack.last()?));
    let role = match e.target.role {
        Role::Holder => placed.holder == Some(target),
        Role::YourPokemon => whose == placed.owner,
        Role::OpponentsActive => whose != placed.owner && is(s, target, InPlay::Active),
        Role::EachPokemonInPlay => true,
        Role::Opponent => false,
    };
    role && e
        .target
        .filter
        .as_ref()
        .is_none_or(|f| top(target).is_some_and(|card| f.passes(card)))
        && e.target.is.is_none_or(|want| is(s, target, want))
}

/// Whether the placed effect applies to the player (a restriction on a player: "your
/// opponent can't play …").
fn applies_to_player(s: &Session, placed: &Placed, player: Player) -> bool {
    let role = match placed.effect.target.role {
        Role::Opponent => player != placed.owner,
        Role::Holder | Role::YourPokemon | Role::OpponentsActive | Role::EachPokemonInPlay => false,
    };
    role && holder_holds(s, placed)
}

/// The Pokémon whose Ability was removed (by bottom card), each with the reason its
/// Ability can't be used.
type Removed = Vec<(Id, Reason)>;

/// Two Abilities that would remove each other (or a longer cycle of them): `Unsupported`,
/// never a guess (`docs/engine.md`, "Restrictions").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemovalCycle;

/// The restriction of a placed effect that removes Abilities, if it is one.
fn remover(placed: &Placed) -> Option<Restriction> {
    match (placed.effect.source, &placed.effect.kind) {
        (
            Source::Ability,
            ContinuousKind::Restriction(
                r @ (Restriction::NoAbilities { .. } | Restriction::NoKnockOutItselfAbilities),
            ),
        ) => Some(*r),
        _ => None,
    }
}

/// Whether the placed remover would remove the Ability of the Pokémon `target` (by bottom
/// card), owned by `whose`, if the remover works.
fn would_remove(s: &Session, placed: &Placed, whose: Player, target: Id) -> Option<Reason> {
    let restriction = remover(placed)?;
    let (_, pk) = find(s, target)?;
    let top = s.card(*pk.stack.last()?)?;
    let ability = top.abilities.first()?;
    let covered = match restriction {
        Restriction::NoAbilities { except } => except != Some(ability.name.as_str()),
        Restriction::NoKnockOutItselfAbilities => matches!(
            cards::of(&top.id).map(|def| &def.effect),
            Some(CardEffect::Pokemon(crate::cards::PokemonEffect {
                ability: Some(a),
                ..
            })) if a.knocks_out_itself
        ),
        Restriction::NoAceSpec | Restriction::NoSpecialConditions => false,
    };
    (covered && applies(s, placed, whose, target)).then_some(match restriction {
        Restriction::NoKnockOutItselfAbilities => Reason::KnockOutAbilityLost,
        _ => Reason::AbilitiesRemoved,
    })
}

/// Ability removal, worked out first (`docs/engine.md`, "Restrictions"): an Ability that
/// removes Abilities works unless removed by another that works. Removers whose working
/// depends on each other in a cycle are a `RemovalCycle`.
fn removal(s: &Session, all: &[Placed]) -> Result<Removed, RemovalCycle> {
    let removers: Vec<&Placed> = all.iter().filter(|p| remover(p).is_some()).collect();
    if removers.is_empty() {
        return Ok(Vec::new());
    }
    let owner_of = |bottom: Id| find(s, bottom).map(|(owner, _)| owner);
    // For each remover, the removers that would remove its own Ability.
    let attackers: Vec<Vec<usize>> = removers
        .iter()
        .map(|r| {
            let holder = r.holder.expect("an Ability's effect has a holder");
            let whose = owner_of(holder).expect("in play");
            (0..removers.len())
                .filter(|&a| would_remove(s, removers[a], whose, holder).is_some())
                .collect()
        })
        .collect();
    // None: not worked out yet.
    let mut works: Vec<Option<bool>> = vec![None; removers.len()];
    loop {
        let mut changed = false;
        for i in 0..removers.len() {
            if works[i].is_some() {
                continue;
            }
            if attackers[i].iter().any(|&a| works[a] == Some(true)) {
                works[i] = Some(false);
                changed = true;
            } else if attackers[i].iter().all(|&a| works[a] == Some(false)) {
                works[i] = Some(true);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    if works.iter().any(Option::is_none) {
        return Err(RemovalCycle);
    }
    let mut removed = Vec::new();
    for (whose, pk) in pokemon(s) {
        let target = pk.stack[0];
        let reason = removers
            .iter()
            .zip(&works)
            .filter(|(_, w)| **w == Some(true))
            .find_map(|(r, _)| would_remove(s, r, whose, target));
        if let Some(reason) = reason {
            removed.push((target, reason));
        }
    }
    Ok(removed)
}

/// Ability removal on the board now: the Pokémon whose Ability was removed, or a cycle.
pub(crate) fn ability_removal(s: &Session) -> Result<Removed, RemovalCycle> {
    removal(s, &placed(s))
}

/// The Has Ability query's removal part: why the Pokémon (by its bottom card) can't use its
/// top card's Ability because a restriction removed it, if one did.
pub(crate) fn ability_removed(s: &Session, bottom: Id) -> Option<Reason> {
    ability_removal(s)
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.0 == bottom)
        .map(|r| r.1)
}

/// The reason a restriction that works stops the player from playing an ACE SPEC card, if
/// one does.
pub(crate) fn ace_spec_restricted(s: &Session, player: Player) -> Option<Reason> {
    in_play(s)
        .iter()
        .filter(|p| p.effect.kind == ContinuousKind::Restriction(Restriction::NoAceSpec))
        .any(|p| applies_to_player(s, p, player))
        .then_some(Reason::AceSpecRestricted)
}

/// Whether a restriction that works keeps the Pokémon (by its bottom card) free of Special
/// Conditions (Festival Grounds).
pub(crate) fn protected_from_conditions(s: &Session, bottom: Id) -> bool {
    let Some((whose, _)) = find(s, bottom) else {
        return false;
    };
    in_play(s)
        .iter()
        .filter(|p| p.effect.kind == ContinuousKind::Restriction(Restriction::NoSpecialConditions))
        .any(|p| applies(s, p, whose, bottom))
}

/// Whether a modifier that works lets the Pokémon (by its bottom card) use an attack twice a
/// turn (Festival Lead with Festival Grounds in play).
pub(crate) fn second_attack(s: &Session, bottom: Id) -> bool {
    let Some((whose, _)) = find(s, bottom) else {
        return false;
    };
    in_play(s)
        .iter()
        .filter(|p| p.effect.kind == ContinuousKind::Modifier(ModifierKind::SecondAttack))
        .any(|p| applies(s, p, whose, bottom))
}

/// The HP of the Pokémon `bottom` (its bottom card): its top card's printed HP with the HP
/// modifiers that apply to it ("gets +20 HP"); a set value wins over changes (the lowest, when
/// several apply), then the changes add up, not below 0. `None` for a Pokémon with no HP (the
/// placeholder), which is never Knocked Out.
pub(crate) fn hp(s: &Session, bottom: Id) -> Option<u32> {
    let (whose, pk) = find(s, bottom)?;
    let printed = s.card(*pk.stack.last()?)?.hp?;
    let amounts: Vec<Amount> = in_play(s)
        .into_iter()
        .filter(|placed| !matches!(placed.effect.source, Source::Attack(_)))
        .filter(|placed| applies(s, placed, whose, bottom))
        .filter_map(|placed| match &placed.effect.kind {
            ContinuousKind::Modifier(ModifierKind::Hp(amount)) => Some(*amount),
            _ => None,
        })
        .collect();
    let set = amounts
        .iter()
        .filter_map(|a| match a {
            Amount::Set(v) => Some(*v),
            Amount::By(_) => None,
        })
        .min();
    if let Some(set) = set {
        return Some(set);
    }
    let by: i64 = amounts
        .iter()
        .map(|a| match a {
            Amount::By(by) => *by as i64,
            Amount::Set(_) => 0,
        })
        .sum();
    Some((printed as i64 + by).max(0) as u32)
}

/// The Prize cards the opponent takes for Knocking Out the Pokémon `bottom` (`docs/engine.md`,
/// "Prizes owed"), read from it as it is now, just before the check ladder moves it: 1, 2 for a
/// Pokémon ex, 3 for a Mega Pokémon ex, changed by each Prize-card modifier in force that
/// applies to it and whose condition matches how it was Knocked Out (`KnockedOutBy`; the
/// Knock Out is about to be written, so the history up to now says how). A set value wins
/// (the lowest), else the changes add up, not below 0.
pub(crate) fn prizes_owed(s: &Session, bottom: Id) -> u32 {
    use crate::card_data::RuleBox;
    let Some((whose, pk)) = find(s, bottom) else {
        return 0;
    };
    let printed = match pk
        .stack
        .last()
        .and_then(|&top| s.card(top))
        .and_then(|c| c.rule_box())
    {
        None => 1,
        Some(RuleBox::Ex) => 2,
        Some(RuleBox::MegaEx) => 3,
    };
    let by_attack =
        crate::game::queries::knocked_out_by_attack_damage(&s.state, bottom, s.state.history.len());
    let matches = |when: &KnockedOutBy| match when {
        KnockedOutBy::Any => true,
        KnockedOutBy::AttackDamage { attacker } => by_attack.is_some_and(|k| {
            k.player != whose
                && attacker.as_ref().is_none_or(|filter| {
                    crate::game::queries::stack_before(&s.state, k.attacker, k.at)
                        .last()
                        .and_then(|&top| s.card(top))
                        .is_some_and(|card| filter.passes(card))
                })
        }),
    };
    let amounts: Vec<Amount> = modifiers_on(s, whose, bottom)
        .into_iter()
        .filter_map(|m| match m {
            ModifierKind::PrizeCards(prizes) if matches(&prizes.when) => Some(prizes.amount),
            _ => None,
        })
        .collect();
    let set = amounts
        .iter()
        .filter_map(|a| match a {
            Amount::Set(v) => Some(*v),
            Amount::By(_) => None,
        })
        .min();
    if let Some(set) = set {
        return set;
    }
    let by: i64 = amounts
        .iter()
        .map(|a| match a {
            Amount::By(by) => *by as i64,
            Amount::Set(_) => 0,
        })
        .sum();
    (printed + by).max(0) as u32
}

/// Whether the placed effect is an effect on the Pokémon `bottom`, as "isn't affected by any
/// effects on your opponent's Active Pokémon" reads it: the Pokémon holds it (its Ability, a
/// Tool or Special Energy attached to it, and in future an earlier attack's effect left on it).
/// An effect held elsewhere (the Stadium, another Pokémon's Ability, a card played this turn)
/// isn't, even when it applies to the Pokémon ([compendium 2095](https://compendium.pokegym.net/ruling/2095/),
/// 2025-01-16: Safeguard on the Active doesn't stop Demolish; [2214](https://compendium.pokegym.net/ruling/2214/),
/// 2025-09-25: Intimidating Fang is on the attacker, so it still reduces Shred).
fn on_it(placed: &Placed, bottom: Id) -> bool {
    placed.holder == Some(bottom)
}

/// The modifiers in force that apply to the Pokémon `bottom` (owned by `whose`), for the
/// damage order's queries: attacks' own modifiers left out.
fn modifiers_on(s: &Session, whose: Player, bottom: Id) -> Vec<&'static ModifierKind> {
    modifiers_from(s, whose, bottom, false)
}

/// As `modifiers_on`; with `skip_on_it`, less the effects on the Pokémon itself (`on_it`).
fn modifiers_from(s: &Session, whose: Player, bottom: Id, skip_on_it: bool) -> Vec<&'static ModifierKind> {
    in_play(s)
        .into_iter()
        .filter(|placed| !matches!(placed.effect.source, Source::Attack(_)))
        .filter(|placed| !(skip_on_it && on_it(placed, bottom)))
        .filter(|placed| applies(s, placed, whose, bottom))
        .filter_map(|placed| match &placed.effect.kind {
            ContinuousKind::Modifier(m) => Some(m),
            ContinuousKind::Restriction(_) => None,
        })
        .collect()
}

/// Damage step 2's modifiers for an attack by `attacker` (owned by `player`, using the attack
/// named `attack`) on `defender`: each `DamageDone` amount that applies. One that targets the
/// opponent's Active (Brave Bangle) applies to its holder's attacks against that Pokémon when
/// it passes the target's filter; any other applies to the attacks of the Pokémon it targets
/// (the holder, your Pokémon), an attack's own only to that attack.
pub(crate) fn damage_done(
    s: &Session,
    player: Player,
    attacker: Id,
    attack: &str,
    defender: Option<Id>,
) -> Vec<Amount> {
    in_play(s)
        .into_iter()
        .filter_map(|placed| {
            let ContinuousKind::Modifier(ModifierKind::DamageDone(amount)) = &placed.effect.kind else {
                return None;
            };
            if let Source::Attack(name) = placed.effect.source
                && (name != attack || placed.holder != Some(attacker))
            {
                return None;
            }
            let holds = match placed.effect.target.role {
                Role::OpponentsActive => {
                    let by_holder = match placed.holder {
                        Some(holder) => holder == attacker,
                        None => placed.owner == player,
                    };
                    by_holder && defender.is_some_and(|d| applies(s, &placed, 1 - player, d))
                }
                _ => applies(s, &placed, player, attacker),
            };
            holds.then_some(*amount)
        })
        .collect()
}

/// Damage step 5's modifiers: each `DamageTaken` amount that applies to the Defending Pokémon
/// `bottom`, owned by `whose`.
/// `skip_on_it`: leave out the effects on the Pokémon itself (`on_it`), for an attack whose
/// damage "isn't affected by any effects on your opponent's Active Pokémon".
pub(crate) fn damage_taken(s: &Session, whose: Player, bottom: Id, skip_on_it: bool) -> Vec<Amount> {
    modifiers_from(s, whose, bottom, skip_on_it)
        .into_iter()
        .filter_map(|m| match m {
            ModifierKind::DamageTaken(amount) => Some(*amount),
            _ => None,
        })
        .collect()
}

/// The Weakness of the Pokémon `bottom` (owned by `whose`), as `cards.json` names the type:
/// its top card's printed one, unless a `Weakness` modifier applies (the first in force wins:
/// the Stadium's, then the Pokémon's in play order).
pub(crate) fn weakness(s: &Session, whose: Player, bottom: Id) -> Option<String> {
    let changed = modifiers_on(s, whose, bottom).into_iter().find_map(|m| match m {
        ModifierKind::Weakness(now) => Some(*now),
        _ => None,
    });
    match changed {
        Some(now) => now.map(|t| t.name().to_string()),
        None => find(s, bottom).and_then(|(_, pk)| s.card(*pk.stack.last()?)?.weakness.clone()),
    }
}

/// The Resistance of the Pokémon `bottom`, as `weakness` works it out.
pub(crate) fn resistance(s: &Session, whose: Player, bottom: Id) -> Option<String> {
    let changed = modifiers_on(s, whose, bottom).into_iter().find_map(|m| match m {
        ModifierKind::Resistance(now) => Some(*now),
        _ => None,
    });
    match changed {
        Some(now) => now.map(|t| t.name().to_string()),
        None => find(s, bottom).and_then(|(_, pk)| s.card(*pk.stack.last()?)?.resistance.clone()),
    }
}

/// Damage step 6: whether a prevention in force stops all damage from an attack to the Pokémon
/// `bottom` (owned by `whose`). `by_opponent`: the attack is the opponent's (not the Pokémon's
/// own, as self-damage is); "by attacks from your opponent's Pokémon" stops only that.
/// `skip_on_it` as for `damage_taken`.
pub(crate) fn attack_damage_prevented(
    s: &Session,
    whose: Player,
    bottom: Id,
    by_opponent: bool,
    skip_on_it: bool,
) -> bool {
    modifiers_from(s, whose, bottom, skip_on_it)
        .into_iter()
        .any(|m| match m {
            ModifierKind::Prevent(Prevented::AttackDamage) => by_opponent,
            ModifierKind::Prevent(Prevented::AllAttackDamage) => true,
            _ => false,
        })
}

/// Whether a prevention in force stops the effects of the opponent's attacks done to the
/// Pokémon `bottom`, owned by `whose` (Mist Energy). Damage isn't an effect.
pub(crate) fn attack_effects_prevented(s: &Session, whose: Player, bottom: Id) -> bool {
    modifiers_on(s, whose, bottom)
        .into_iter()
        .any(|m| matches!(m, ModifierKind::Prevent(Prevented::AttackEffects)))
}

/// The player's Active's cost changes of one kind that apply, from the continuous effects in
/// play (an attack's own only for that attack).
fn cost_changes(
    s: &Session,
    player: Player,
    pick: fn(&ModifierKind) -> Option<&CostChange>,
    attack: Option<&str>,
) -> Vec<&'static CostChange> {
    let Some(active) = s.state.players[player as usize]
        .active
        .as_ref()
        .map(|pk| pk.stack[0])
    else {
        return Vec::new();
    };
    cost_changes_of(s, player, active, pick, attack)
}

/// As `cost_changes`, for the player's Pokémon `target` (its bottom card) where it is now.
fn cost_changes_of(
    s: &Session,
    player: Player,
    active: Id,
    pick: fn(&ModifierKind) -> Option<&CostChange>,
    attack: Option<&str>,
) -> Vec<&'static CostChange> {
    in_play(s)
        .into_iter()
        .filter(|placed| match placed.effect.source {
            Source::Attack(name) => attack == Some(name) && placed.holder == Some(active),
            _ => true,
        })
        .filter(|placed| applies(s, placed, player, active))
        .filter_map(|placed| match &placed.effect.kind {
            ContinuousKind::Modifier(m) => pick(m),
            ContinuousKind::Restriction(_) => None,
        })
        .collect()
}

fn attack_change(k: &ModifierKind) -> Option<&CostChange> {
    match k {
        ModifierKind::AttackCost(c) => Some(c),
        _ => None,
    }
}

fn retreat_change(k: &ModifierKind) -> Option<&CostChange> {
    match k {
        ModifierKind::RetreatCost(c) => Some(c),
        _ => None,
    }
}

/// The cost of the player's Active's attack at `position`: its printed cost with the attack
/// cost modifiers that apply (`modified_cost`). None when there's no such attack.
pub(crate) fn attack_cost(s: &Session, player: Player, position: u8) -> Option<Vec<String>> {
    let pk = s.state.players[player as usize].active.as_ref()?;
    let attack = s.card(*pk.stack.last()?)?.attacks.get(position as usize)?;
    let changes = cost_changes(s, player, attack_change, Some(attack.name.as_str()));
    Some(modified_cost(&attack.cost, &changes))
}

/// The cost of the attack at `position` on the top card of the player's Pokémon `bottom`, with
/// the attack cost modifiers that apply to it where it is now (the Can attack line rules'
/// Energy piece, for a Pokémon on the Bench too). None when there's no such attack.
pub(crate) fn attack_cost_of(s: &Session, player: Player, bottom: Id, position: u8) -> Option<Vec<String>> {
    let (_, pk) = find(s, bottom)?;
    let attack = s.card(*pk.stack.last()?)?.attacks.get(position as usize)?;
    let changes = cost_changes_of(s, player, bottom, attack_change, Some(attack.name.as_str()));
    Some(modified_cost(&attack.cost, &changes))
}

/// The player's Active's Retreat Cost, in {C}: its top card's printed cost with the Retreat
/// Cost modifiers that apply (`modified_cost`).
pub(crate) fn retreat_cost(s: &Session, player: Player) -> u32 {
    let Some(pk) = s.state.players[player as usize].active.as_ref() else {
        return 0;
    };
    let printed = pk
        .stack
        .last()
        .and_then(|&id| s.card(id))
        .and_then(|c| c.retreat)
        .unwrap_or(0);
    let changes = cost_changes(s, player, retreat_change, None);
    if changes.is_empty() {
        return printed;
    }
    let printed = vec![Type::Colorless.name().to_string(); printed as usize];
    modified_cost(&printed, &changes).len() as u32
}

/// A cost (symbols as `cards.json` names them) with its changes: a set wins over every
/// addition and reduction (the fewest symbols, when several sets apply); otherwise the
/// additions, then the reductions, each taking away one symbol of its type ({C} unless it
/// names one) when there is one left, so no symbol goes below 0.
pub fn modified_cost(printed: &[String], changes: &[&CostChange]) -> Vec<String> {
    let names = |types: &[Type]| types.iter().map(|t| t.name().to_string()).collect::<Vec<_>>();
    let set = changes
        .iter()
        .filter_map(|c| match c {
            CostChange::Set(types) => Some(types),
            _ => None,
        })
        .min_by_key(|types| types.len());
    if let Some(types) = set {
        return names(types);
    }
    let mut cost = printed.to_vec();
    for change in changes {
        if let CostChange::More(types) = change {
            cost.extend(names(types));
        }
    }
    for change in changes {
        if let CostChange::Less(types) = change {
            for t in types {
                if let Some(i) = cost.iter().rposition(|s| s == t.name()) {
                    cost.remove(i);
                }
            }
        }
    }
    cost
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(symbols: &[Type]) -> Vec<String> {
        symbols.iter().map(|t| t.name().to_string()).collect()
    }

    #[test]
    fn a_set_wins_over_additions_and_reductions() {
        let set = CostChange::Set(vec![Type::Colorless]);
        let less = CostChange::Less(vec![Type::Colorless]);
        let more = CostChange::More(vec![Type::Colorless]);
        let printed = cost(&[Type::Colorless, Type::Colorless, Type::Colorless]);
        assert_eq!(
            modified_cost(&printed, &[&less, &set, &more]),
            cost(&[Type::Colorless])
        );
    }

    #[test]
    fn reductions_come_after_additions_and_never_go_below_0() {
        let more = CostChange::More(vec![Type::Colorless]);
        let less = CostChange::Less(vec![Type::Colorless, Type::Colorless, Type::Colorless]);
        let printed = cost(&[Type::Fire, Type::Colorless]);
        // {F}{C} +{C} = {F}{C}{C}; −{C}{C}{C} takes both {C} and leaves the {F}.
        assert_eq!(modified_cost(&printed, &[&less, &more]), cost(&[Type::Fire]));
    }

    #[test]
    fn a_typed_reduction_takes_only_its_type() {
        let less = CostChange::Less(vec![Type::Fire]);
        let printed = cost(&[Type::Water, Type::Colorless]);
        assert_eq!(modified_cost(&printed, &[&less]), printed);
        let printed = cost(&[Type::Fire, Type::Colorless]);
        assert_eq!(modified_cost(&printed, &[&less]), cost(&[Type::Colorless]));
    }
}
