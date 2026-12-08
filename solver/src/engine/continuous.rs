//! Continuous effects (`docs/engine.md`, "Continuous effects, Provides, restrictions,
//! lockouts"): the one declaration a card file states each in, and the queries that collect
//! the ones that apply. Never stored: worked out from the board each time.

use crate::cards::{self, CardEffect};
use crate::game::state::Pokemon;
use crate::game::{Id, Player};

use super::{Filter, Session, Type};

/// One continuous effect that changes a value: where it comes from, whom it applies to, when,
/// and what it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub source: Source,
    pub target: Target,
    /// What must hold of the Pokémon the source is on (its top card): Brave Bangle's "If the
    /// Pokémon this card is attached to has no Rule Box". A Stadium has no such Pokémon, so a
    /// condition there never holds.
    pub condition: Option<Filter>,
    pub kind: ModifierKind,
}

/// Where a continuous effect comes from. The `card!` macro sets it from where the card file
/// declares it (`tool:`/`energy:` attached, `stadium:` the Stadium, a Pokémon's `continuous:`
/// its Ability), except a modifier marked as its attack's own (`.of_attack(…)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A Tool or Special Energy attached to a Pokémon in play (the holder).
    Attached,
    /// The Ability of a Pokémon in play (the holder). It applies while the Pokémon has the
    /// Ability: always, until Ability removal (M6b 04).
    Ability,
    /// The Stadium in play. "Your" is its owner's.
    Stadium,
    /// The attack of this name, on its own cost ("this attack costs {C} less for each…").
    Attack(&'static str),
}

/// Whom a modifier applies to: Pokémon by role, relative to the source's owner (the holder's,
/// or the Stadium's), and of those, the ones whose top card passes the filter.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub role: Role,
    pub filter: Option<Filter>,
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
}

/// What a modifier changes. Attack cost and Retreat Cost apply from M6b; the others are
/// declared in card files now and applied in M8 (`docs/engine.md`, the damage order).
#[derive(Clone, Debug, PartialEq)]
pub enum ModifierKind {
    AttackCost(CostChange),
    RetreatCost(CostChange),
    /// Damage done by attacks (damage step 2): with the holder as target, by its attacks; with
    /// another target, by the holder's attacks to it (Brave Bangle: the opponent's Active ex).
    /// Applied in M8.
    DamageDone(Amount),
    /// Damage done to the target by attacks (damage step 5). Applied in M8.
    DamageTaken(Amount),
    /// What attacks by the opponent's Pokémon can't do to the target (damage step 6, or no
    /// effects). Applied in M8.
    Prevent(Prevented),
    /// The target's HP. Applied in M8.
    Hp(Amount),
    /// The target's Weakness is now this type, or with none, it has no Weakness. Applied in M8.
    Weakness(Option<Type>),
    /// The target's Resistance is now this type, or with none, it has none. Applied in M8.
    Resistance(Option<Type>),
    /// Prize cards the opponent takes for Knocking Out the target. Applied in M8.
    PrizeCards(Amount),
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
        }
    }
}

impl ValueKind {
    /// Whether the engine applies modifiers of this kind yet: costs from M6b, the damage order's
    /// kinds from M8.
    pub fn applied(self) -> bool {
        match self {
            ValueKind::AttackCost | ValueKind::RetreatCost => true,
            ValueKind::DamageDone
            | ValueKind::DamageTaken
            | ValueKind::Prevent
            | ValueKind::Hp
            | ValueKind::Weakness
            | ValueKind::Resistance
            | ValueKind::PrizeCards => false,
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
    /// "Prevent all effects of attacks used by your opponent's Pokémon done to this Pokémon."
    AttackEffects,
}

/// Where a continuous effect sits in play, for working out whom it applies to.
struct Placed<'s> {
    modifier: &'s Modifier,
    owner: Player,
    /// The Pokémon the source is on (its bottom card), none for the Stadium.
    holder: Option<Id>,
}

/// Every continuous effect in play, with its owner and holder: the Stadium's, then each
/// Pokémon's (its Ability's and its attacks' own, then its attached cards'), both players.
fn in_play<'s>(s: &'s Session) -> Vec<Placed<'s>> {
    let defined = |id: Id| s.card(id).and_then(|c| cards::of(&c.id));
    let mut out = Vec::new();
    for &id in &s.state.stadium {
        let (Some(def), Some(info)) = (defined(id), s.state.cards.get(&id)) else {
            continue;
        };
        out.extend(def.continuous.iter().map(|modifier| Placed {
            modifier,
            owner: info.owner,
            holder: None,
        }));
    }
    for (owner, pk) in pokemon(s) {
        let top = pk.stack.last().copied();
        for id in top.into_iter().chain(pk.attached.iter().copied()) {
            let Some(def) = defined(id) else { continue };
            // A Pokémon card's modifiers count only as its top card; an attached card's only
            // when it's a Tool or an Energy.
            let fits = match def.effect {
                CardEffect::Pokemon(_) => Some(id) == top,
                CardEffect::Tool | CardEffect::Energy(_) => Some(id) != top,
                _ => false,
            };
            if fits {
                out.extend(def.continuous.iter().map(|modifier| Placed {
                    modifier,
                    owner,
                    holder: Some(pk.stack[0]),
                }));
            }
        }
    }
    out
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

/// Whether the placed modifier applies to `target` (by its bottom card), owned by `whose`.
fn applies(s: &Session, placed: &Placed, whose: Player, target: Id) -> bool {
    let m = placed.modifier;
    let top = |bottom: Id| find(s, bottom).and_then(|(_, pk)| s.card(*pk.stack.last()?));
    if let Some(condition) = &m.condition {
        let holds = placed
            .holder
            .and_then(top)
            .is_some_and(|card| condition.passes(card));
        if !holds {
            return false;
        }
    }
    let is_active = s.state.players[whose as usize]
        .active
        .as_ref()
        .is_some_and(|pk| pk.stack[0] == target);
    let role = match m.target.role {
        Role::Holder => placed.holder == Some(target),
        Role::YourPokemon => whose == placed.owner,
        Role::OpponentsActive => whose != placed.owner && is_active,
        Role::EachPokemonInPlay => true,
    };
    role && m
        .target
        .filter
        .as_ref()
        .is_none_or(|f| top(target).is_some_and(|card| f.passes(card)))
}

/// The player's Active's cost changes of one kind that apply, from the continuous effects in
/// play (an attack's own only for that attack).
fn cost_changes<'s>(
    s: &'s Session,
    player: Player,
    pick: fn(&ModifierKind) -> Option<&CostChange>,
    attack: Option<&str>,
) -> Vec<&'s CostChange> {
    let Some(active) = s.state.players[player as usize]
        .active
        .as_ref()
        .map(|pk| pk.stack[0])
    else {
        return Vec::new();
    };
    in_play(s)
        .into_iter()
        .filter(|placed| match placed.modifier.source {
            Source::Attack(name) => attack == Some(name) && placed.holder == Some(active),
            _ => true,
        })
        .filter(|placed| applies(s, placed, player, active))
        .filter_map(|placed| pick(&placed.modifier.kind))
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
