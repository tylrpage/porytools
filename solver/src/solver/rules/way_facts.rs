//! What the pieces' ways read of the card files, by DSL word (the effect facts, `facts.rs`),
//! never by card name: switching cards, deck-to-hand searches, Rare Candy, effects that attach
//! Energy or discard Tools; and what the Energy piece asks of X (`Cost`). Read by the board
//! rules (`board.rs`) and the pieces' outs, piece with no way and draw groups
//! (`piece_outs.rs`).

use crate::card_data::{Card, Kind};
use crate::cards::{self, CardEffect, Script, Unit};
use crate::engine::continuous;
use crate::engine::{Filter, Session, Type};
use crate::game::action::Zone;
use crate::game::{Id, Player};

use super::super::Goal;
use super::super::facts;
use super::plain_draw;

/// Whether these rules answer the goal: a part of pieces (Can attack, Energy attached, In play
/// of 1), an `or` of them, or an `and` of those and In hand parts whose wanted Pokémon ask for
/// Energy at most once (`docs/solver.md`, "Several board parts in one `and`"): one part asking
/// for Energy, or several Can attack and Energy attached parts that name the same Pokémon and
/// fold into one wanted Pokémon ("The list"). Two wanted Pokémon that both ask for Energy are
/// not answered yet.
pub(super) fn covers(goal: &Goal) -> bool {
    match goal {
        Goal::And { parts } => {
            let energy: Vec<&Goal> = parts.iter().filter(|p| asks_energy(p)).collect();
            parts
                .iter()
                .all(|p| of_pieces(p) || matches!(p, Goal::InHand { .. }))
                && parts.iter().any(of_pieces)
                && match energy[..] {
                    [] | [_] => true,
                    [first, ..] => {
                        let name = folded_name(first);
                        name.is_some() && energy.iter().all(|p| folded_name(p) == name)
                    }
                }
        }
        goal => of_pieces(goal),
    }
}

/// Whether a part asks Energy of a wanted Pokémon: a Can attack or Energy attached part, or an
/// `or` holding one.
fn asks_energy(goal: &Goal) -> bool {
    match goal {
        Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => true,
        Goal::Or { parts } => parts.iter().any(asks_energy),
        _ => false,
    }
}

/// The Pokémon a Can attack or Energy attached part names: the parts that fold into one wanted
/// Pokémon by it.
pub(super) fn folded_name(goal: &Goal) -> Option<&str> {
    match goal {
        Goal::CanAttack { pokemon, .. } | Goal::EnergyAttached { pokemon, .. } => Some(pokemon),
        _ => None,
    }
}

/// A goal the pieces answer: a Can attack part, an Energy attached part, an In play part of 1,
/// or an `or` of them.
fn of_pieces(goal: &Goal) -> bool {
    match goal {
        Goal::CanAttack { .. } | Goal::EnergyAttached { .. } | Goal::InPlay { at_least: 1, .. } => true,
        Goal::Or { parts } => !parts.is_empty() && parts.iter().all(of_pieces),
        _ => false,
    }
}

/// One ask of the Energy piece: the cost of an attack (by its position on X's top card), or at
/// least `at_least` units of Energy that count as `ty` (with none, Energy cards), as an Energy
/// attached part counts them (`Search::holds_on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Attack(u8),
    Units { ty: Option<Type>, at_least: u32 },
}

/// What the Energy piece asks of X: its asks, one per Can attack and Energy attached part folded
/// into the wanted Pokémon (`docs/solver.md`, "The list"), each counted on its own on X.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Cost(pub(super) Vec<Ask>);

impl Default for Cost {
    fn default() -> Self {
        Cost(vec![Ask::Attack(0)])
    }
}

/// The type an Energy attached part names (`cards.json`'s name), none for Any.
pub(super) fn energy_type(energy: &Option<String>) -> Option<Type> {
    energy.as_deref().and_then(cards::type_named)
}

impl Ask {
    /// The units the player's Pokémon `x` (by its bottom card) is short of, with `more`
    /// attached too: `u32::MAX` when it isn't in play or has no such attack.
    fn short(self, s: &Session, player: Player, x: Id, holder: &Card, attached: &[&Card]) -> u32 {
        match self {
            Ask::Attack(position) => {
                let Some(cost) = continuous::attack_cost_of(s, player, x, position) else {
                    return u32::MAX;
                };
                let units: Vec<Unit> = attached
                    .iter()
                    .flat_map(|card| cards::energy_provided(card, holder))
                    .collect();
                shortage(&units, &cost)
            }
            Ask::Units { .. } => self.short_printed(holder, attached),
        }
    }

    /// The units a card that can be X, out of play, would be short of with only `attached` on
    /// it: its printed cost for an attack.
    fn short_printed(self, holder: &Card, attached: &[&Card]) -> u32 {
        match self {
            Ask::Attack(position) => {
                let Some(cost) = holder.attacks.get(position as usize).map(|a| &a.cost) else {
                    return u32::MAX;
                };
                let units: Vec<Unit> = attached
                    .iter()
                    .flat_map(|card| cards::energy_provided(card, holder))
                    .collect();
                shortage(&units, cost)
            }
            Ask::Units { ty, at_least } => {
                let counted = match ty {
                    // Energy cards, for Any.
                    None => attached.iter().filter(|c| c.kind == Kind::Energy).count(),
                    Some(ty) => attached
                        .iter()
                        .flat_map(|card| cards::energy_provided(card, holder))
                        .filter(|u| u.counts_for(ty.name()))
                        .count(),
                };
                at_least.saturating_sub(counted as u32)
            }
        }
    }
}

impl Cost {
    /// How short the player's Pokémon `x` (by its bottom card) is, with `more` attached too:
    /// `u32::MAX` when it isn't in play or has no such attack. One ask: its units. Several: the
    /// fewest Energy cards of the decklist that meet them all (`folded_short`).
    pub(super) fn short(&self, s: &Session, player: Player, x: Id, more: &[&Card]) -> u32 {
        let me = &s.state().players[player as usize];
        let Some(pk) = me.active.iter().chain(&me.bench).find(|pk| pk.stack[0] == x) else {
            return u32::MAX;
        };
        let Some(holder) = pk.stack.last().and_then(|&id| s.card(id)) else {
            return u32::MAX;
        };
        let attached: Vec<&Card> = pk
            .attached
            .iter()
            .filter_map(|&id| s.card(id))
            .chain(more.iter().copied())
            .collect();
        if let [ask] = self.0[..] {
            return ask.short(s, player, x, holder, &attached);
        }
        let energy = decklist_energy(s, player);
        folded_short(&energy, holder, &attached, |on| {
            self.0
                .iter()
                .map(|ask| ask.short(s, player, x, holder, on))
                .collect()
        })
    }

    /// How short a card that can be X, out of play, would be with only `attached` on it (its
    /// printed costs), as `short` counts it; `energy` is the decklist's Energy cards.
    pub(super) fn short_printed(&self, holder: &Card, attached: &[&Card], energy: &[&Card]) -> u32 {
        if let [ask] = self.0[..] {
            return ask.short_printed(holder, attached);
        }
        folded_short(energy, holder, attached, |on| {
            self.0.iter().map(|ask| ask.short_printed(holder, on)).collect()
        })
    }
}

/// The Energy cards of the player's decklist, one per print.
pub(super) fn decklist_energy<'c>(s: &Session<'c>, player: Player) -> Vec<&'c Card> {
    let cards = s.card_data();
    s.record().start.players[player as usize]
        .deck
        .contents
        .iter()
        .flatten()
        .filter_map(|(print, _)| cards.of_print(print))
        .filter(|card| card.kind == Kind::Energy)
        .collect()
}

/// How short X is of several asks: 0 when each is met; else the fewest Energy cards of the
/// decklist (`energy`, any number of each) that meet them all once attached, at least 1 and at
/// most the sum of each ask's shortage (the most one card fills is one, so the turn's attachment
/// alone meets them only at 1). `shorts` gives each ask's shortage with the cards attached.
fn folded_short<'a>(
    energy: &[&'a Card],
    holder: &Card,
    attached: &[&'a Card],
    shorts: impl Fn(&[&'a Card]) -> Vec<u32>,
) -> u32 {
    let each = shorts(attached);
    if each.contains(&u32::MAX) {
        return u32::MAX;
    }
    if each.iter().all(|&s| s == 0) {
        return 0;
    }
    let sum: u32 = each.iter().sum();
    // One card of each kind of units it provides.
    let mut kinds: Vec<(&Card, Vec<Unit>)> = Vec::new();
    for &card in energy {
        let units = cards::energy_provided(card, holder);
        if !kinds.iter().any(|(_, u)| *u == units) {
            kinds.push((card, units));
        }
    }
    let kinds: Vec<&Card> = kinds.into_iter().map(|(c, _)| c).collect();
    fn meets<'a>(
        kinds: &[&'a Card],
        from: usize,
        left: u32,
        on: &mut Vec<&'a Card>,
        shorts: &impl Fn(&[&'a Card]) -> Vec<u32>,
    ) -> bool {
        if left == 0 {
            return shorts(on).iter().all(|&s| s == 0);
        }
        for i in from..kinds.len() {
            on.push(kinds[i]);
            let met = meets(kinds, i, left - 1, on, shorts);
            on.pop();
            if met {
                return true;
            }
        }
        false
    }
    for k in 1..sum {
        let mut on = attached.to_vec();
        if meets(&kinds, 0, k, &mut on, &shorts) {
            return k;
        }
    }
    sum
}

/// The script of the card's activated Ability when it is a plain draw (Lunar Cycle).
pub(super) fn plain_draw_ability(card: &Card) -> Option<&'static Script> {
    let CardEffect::Pokemon(pokemon) = &cards::of(&card.id)?.effect else {
        return None;
    };
    let ability = pokemon.ability.as_ref().filter(|a| a.trigger.is_none())?;
    plain_draw(&ability.script).then_some(&ability.script)
}

/// The scripts a card's effects run when played or used this turn: a Trainer's, an Energy's
/// attach trigger, a Pokémon's Ability (not its attacks: attacking ends the turn).
fn turn_scripts(card: &Card) -> Vec<&'static Script> {
    match cards::of(&card.id).map(|def| &def.effect) {
        Some(CardEffect::Item(script) | CardEffect::Supporter(script)) => vec![script],
        Some(CardEffect::Energy(e)) => e.on_attach.iter().map(|t| &t.script).collect(),
        Some(CardEffect::Pokemon(p)) => p.ability.iter().map(|a| &a.script).collect(),
        _ => Vec::new(),
    }
}

/// Whether one of the card's effects this turn can take a Pokémon out of play (Dudunsparce's
/// Run Away Draw shuffles itself into the deck): from the Bench, that makes room.
pub(super) fn makes_bench_room(card: &Card) -> bool {
    turn_scripts(card)
        .into_iter()
        .any(|script| facts::of_script(script).any(|f| f.takes_from_play))
}

/// Whether the card is a Trainer whose effect switches the player's Active (`switch_active`,
/// in any mode of a "Choose 1").
pub(super) fn switching(card: &Card) -> bool {
    card.kind == Kind::Trainer
        && turn_scripts(card)
            .into_iter()
            .any(|script| facts::of_script(script).any(|f| f.switches_your_active))
}

/// The filters of the card's searches of the deck into the hand (a Trainer's, an Ability's).
pub(super) fn deck_searches(card: &Card) -> Vec<&'static Filter> {
    if card.kind == Kind::Energy {
        return Vec::new();
    }
    turn_scripts(card)
        .into_iter()
        .flat_map(facts::of_script)
        .filter_map(|f| f.search)
        .filter(|search| search.from == Zone::Deck && search.to == Zone::Hand)
        .map(|search| search.filter)
        .collect()
}

/// The filters of the card's searches of the discard pile into the hand (a recovery: Night
/// Stretcher).
pub(super) fn discard_searches(card: &Card) -> Vec<&'static Filter> {
    if card.kind == Kind::Energy {
        return Vec::new();
    }
    turn_scripts(card)
        .into_iter()
        .flat_map(facts::of_script)
        .filter_map(|f| f.search)
        .filter(|search| search.from == Zone::Discard && search.to == Zone::Hand)
        .map(|search| search.filter)
        .collect()
}

/// Whether the card can take part in a way of some piece: an Energy card, a Pokémon, a
/// Trainer that switches, searches (the deck or the discard pile), attaches Energy or is Rare Candy, a Stadium, a card that
/// discards Tools.
pub(super) fn has_a_way(card: &Card) -> bool {
    match card.kind {
        Kind::Energy | Kind::Pokemon => true,
        Kind::Trainer => {
            switching(card)
                || !deck_searches(card).is_empty()
                || !discard_searches(card).is_empty()
                || attaches(card).is_some()
                || rare_candy(card)
                || card.is_stadium()
                || discards_tools(card)
        }
    }
}

/// Whether the card is a Trainer whose effect discards Pokémon Tools in play (Tool Scrapper).
pub(super) fn discards_tools(card: &Card) -> bool {
    card.kind == Kind::Trainer
        && turn_scripts(card)
            .into_iter()
            .any(|script| facts::of_script(script).any(|f| f.discards_tools))
}

/// Whether the card is a Trainer whose effect evolves a Basic straight to a Stage 2 (Rare
/// Candy).
pub(super) fn rare_candy(card: &Card) -> bool {
    card.kind == Kind::Trainer
        && turn_scripts(card)
            .into_iter()
            .any(|script| facts::of_script(script).any(|f| f.evolves_skipping_stage_1))
}

/// The filter of the Pokémon an effect of the card attaches Energy onto (`attach`, a Trainer's
/// or an Ability's), if it has one.
pub(super) fn attaches(card: &Card) -> Option<&'static Filter> {
    if card.kind == Kind::Energy {
        return None;
    }
    turn_scripts(card)
        .into_iter()
        .flat_map(facts::of_script)
        .find(|f| f.attach.is_some())
        .and_then(|f| f.reads_in_play)
}

/// The units a cost is short of from these units: its symbols less the most the units can pay
/// at once (typed symbols each by a unit of the type, {C} by any unit left).
pub(super) fn shortage(units: &[Unit], cost: &[String]) -> u32 {
    let colorless = Type::Colorless.name();
    let typed: Vec<&str> = cost
        .iter()
        .map(String::as_str)
        .filter(|s| *s != colorless)
        .collect();
    fn augment(
        i: usize,
        typed: &[&str],
        units: &[Unit],
        seen: &mut [bool],
        owner: &mut [Option<usize>],
    ) -> bool {
        for u in 0..units.len() {
            if seen[u] || !units[u].counts_for(typed[i]) {
                continue;
            }
            seen[u] = true;
            if owner[u].is_none_or(|j| augment(j, typed, units, seen, owner)) {
                owner[u] = Some(i);
                return true;
            }
        }
        false
    }
    let mut owner = vec![None; units.len()];
    let matched = (0..typed.len())
        .filter(|&i| augment(i, &typed, units, &mut vec![false; units.len()], &mut owner))
        .count();
    let left = units.len() - matched;
    let colorless_paid = (cost.len() - typed.len()).min(left);
    (cost.len() - matched - colorless_paid) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(types: &[&[Type]]) -> Vec<Unit> {
        types.iter().map(|t| Unit(t.to_vec())).collect()
    }

    fn cost(symbols: &[&str]) -> Vec<String> {
        symbols.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_shortage_counts_typed_symbols_first_then_colorless_from_the_units_left() {
        let f = Type::Fighting;
        let c = Type::Colorless;
        assert_eq!(shortage(&[], &cost(&["Fighting", "Fighting"])), 2);
        assert_eq!(shortage(&units(&[&[f]]), &cost(&["Fighting", "Fighting"])), 1);
        // A Colorless unit pays only {C}.
        assert_eq!(shortage(&units(&[&[c]]), &cost(&["Fighting", "Colorless"])), 1);
        assert_eq!(shortage(&units(&[&[f]]), &cost(&["Fighting", "Colorless"])), 1);
        assert_eq!(
            shortage(&units(&[&[f], &[c]]), &cost(&["Fighting", "Colorless"])),
            0
        );
        assert_eq!(shortage(&units(&[&[c], &[c]]), &cost(&["Fighting"])), 1);
    }
}
