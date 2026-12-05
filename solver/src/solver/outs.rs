//! The goal's outs (M6 22, `docs/solver.md`, "Outs and goal-aware chance steps"): worked out
//! from the decklist's card files, never listed by the player, and shown on every result so
//! the player can spot a missing or unsupported one.
//!
//! A card of the decklist with a copy still in the deck (as the player knew it) is an out when
//! it is:
//! - a card the goal names;
//! - a **search** whose filter can find, still in the deck, a goal card or another out (into
//!   the hand, or into play for a goal that reads more than the hand): Poké Pad for a Pokémon
//!   without a Rule Box the goal names, Meowth ex while a Supporter it can find is an out;
//! - a **recovery** whose filter can find a goal card or an out in the discard pile;
//! - a **draw**;
//! - a **requirement** (ADR 0005): a card that meets an out's unmet requirement of a kind or
//!   name.
//!
//! Only cards the player could use this turn with the card drawn: an Item's effect, a
//! Supporter's while the turn's Supporter isn't played, a Pokémon's Ability (benched from the
//! hand, it can use it). Searches that find outs make it a least fixpoint: a card is an out
//! only through cards already outs, so a search never makes itself one by finding its own
//! copies. **Requirements**: what an out's costs and conditions read by kind or name (the
//! Basic Fighting Energy Lunar Cycle discards, Solrock in play for it), less the other outs
//! and the names already in play; and so is what an Ability of a Pokémon in play still to use
//! this turn requires, when it can bring a goal card or an out (the Lunatone on the Bench
//! drawing after Lillie's Determination). Read from the scripts by DSL word (`requires`),
//! never by card name. A cost that reads only a count (Ultra Ball's two discards) makes no
//! card an out.
//!
//! A card listed as an out that can't help in some line only costs ticket 23 speed, never
//! exactness: classes kept apart are always exact.
//!
//! **A second copy of an Ability isn't an out** (M6 33, `SpeedUps::ability_copies`; the result
//! always): a Pokémon isn't an out by an activated Ability limited to one a turn by name ("You
//! can't use more than 1 Lunar Cycle Ability each turn") while a Pokémon of the player's in
//! play has that Ability and nothing can take it out of play or evolve it this turn. Whatever
//! the copy drawn could do with it, the one in play can (the same conditions, read in play),
//! and once one has used it neither can again. Outs only decide classes and keys, so leaving
//! it out is exact; it is then a harmless card for "Thin before the shuffle" (`thin.rs`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect, Script, Status};
use crate::engine::{Condition, Effect};
use crate::game::action::Zone;
use crate::game::queries::{abilities_used_this_turn, supporter_played_this_turn};
use crate::game::record::Contents;
use crate::game::{self, Id, Player, Print, Record, State, Viewer};

use super::reach::{names, reads_only_the_hand};
use super::{Goal, Search, SolveError};
use crate::engine::Session;

/// The goal's outs at a node.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outs {
    /// By kind, then in the decklist's order.
    pub outs: Vec<Out>,
}

impl Outs {
    /// What kind of out the print is, if it is one.
    pub fn kind_of(&self, print: &str) -> Option<OutKind> {
        self.outs.iter().find(|o| o.print == print).map(|o| o.kind)
    }
}

/// A card of the decklist that, drawn, can get the player to the goal this turn, or that an
/// out not spent still requires.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Out {
    pub print: Print,
    pub kind: OutKind,
    /// Whether the engine runs the card's effects (`cards::status`); an unsupported out is
    /// treated as blank.
    pub supported: bool,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutKind {
    /// A card the goal names.
    Named,
    /// Searches the deck for a goal card.
    Search,
    /// Takes a goal card back from the discard pile.
    Recovery,
    /// Draws.
    Draw,
    /// Meets an unmet requirement of an out not spent, of a kind or name (the Basic Fighting
    /// Energy Lunar Cycle discards, Solrock in play for it).
    Requirement,
}

/// The goal's outs at `node` of `record` (`None`: its start), from what the turn player knew
/// there.
pub fn outs(cards: &Cards, record: &Record, node: Option<usize>, goal: &Goal) -> Result<Outs, SolveError> {
    let state = game::fold(record, node).map_err(SolveError::Record)?;
    let player = state.turn_player().ok_or(SolveError::NotATurn)?;
    let seen = match record.viewpoint {
        Viewer::Player(viewer) if viewer == player => record.clone(),
        Viewer::Player(_) => return Err(SolveError::NotYourTurn),
        Viewer::All => game::project(record, player).map_err(SolveError::Record)?,
    };
    let known = game::as_they_knew_it(&seen, node, player).map_err(SolveError::Record)?;
    let state = game::fold(&known, node).map_err(SolveError::Record)?;
    let decklist = known.start.players[player as usize].deck.contents.clone();
    Ok(outs_at(cards, goal, &state, player, decklist.as_ref(), true))
}

impl Search<'_> {
    /// The goal's outs at the search's start.
    pub(super) fn outs(&self, s: &Session) -> Outs {
        let decklist = s.record().start.players[self.player as usize]
            .deck
            .contents
            .as_ref();
        outs_at(
            self.cards,
            self.goal,
            s.state(),
            self.player,
            decklist,
            self.speed_ups.ability_copies,
        )
    }
}

/// The goal's outs in `state` for `player`, whose decklist is `decklist` (none known: none);
/// with `ability_copies`, a second copy of an Ability isn't an out.
pub(super) fn outs_at(
    cards: &Cards,
    goal: &Goal,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
) -> Outs {
    outs_and_kinds(cards, goal, state, player, decklist, ability_copies).0
}

/// As `outs_at`, with what kind of out each print of the decklist would be wherever its
/// copies are (an out in the hand with no copy left in the deck included).
pub(super) fn outs_and_kinds(
    cards: &Cards,
    goal: &Goal,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
) -> (Outs, Vec<(Print, OutKind)>) {
    let Some(list) = decklist else {
        return (Outs::default(), Vec::new());
    };
    let me = &state.players[player as usize];
    let print_count = |ids: &[Id], print: &str| {
        ids.iter()
            .filter(|&&id| state.print_of(id) == Some(print))
            .count()
    };
    let in_deck = |print: &str, copies: u32| {
        let mut gone = print_count(&me.hand, print)
            + print_count(&me.discard, print)
            + print_count(&me.lost_zone, print)
            + print_count(&me.prizes, print);
        for pk in me.active.iter().chain(&me.bench) {
            gone += print_count(&pk.stack, print) + print_count(&pk.attached, print);
        }
        copies as usize > gone
    };
    let all: Vec<(&Print, &Card, bool)> = list
        .iter()
        .filter_map(|(print, copies)| Some((print, cards.of_print(print)?, in_deck(print, *copies))))
        .collect();
    let to_play = !reads_only_the_hand(goal);
    let supporter_played = supporter_played_this_turn(state, cards, player);
    let given = if ability_copies {
        given_in_play(cards, state, player, list)
    } else {
        Vec::new()
    };
    let scripts: Vec<Option<&Script>> = all
        .iter()
        .map(|(_, card, _)| usable_script(card, supporter_played, &given))
        .collect();

    // What kind of out each print of the decklist would be, wherever its copies are: the
    // least fixpoint from the goal's cards, a search or recovery becoming an out once it can
    // find a goal card or an out.
    let mut kinds: Vec<Option<OutKind>> = all
        .iter()
        .map(|(print, card, _)| names_card(goal, print, card).then_some(OutKind::Named))
        .collect();
    // The Abilities of the player's Pokémon in play still to use this turn that can bring a
    // goal card or an out (Lunar Cycle draws): what they require is an out too.
    let in_play_scripts: Vec<&Script> = loop {
        let in_deck: Vec<&Card> = all
            .iter()
            .zip(&kinds)
            .filter(|((_, _, in_deck), kind)| *in_deck && kind.is_some())
            .map(|((_, card, _), _)| *card)
            .collect();
        let in_discard: Vec<&Card> = me
            .discard
            .iter()
            .filter_map(|&id| {
                let print = state.print_of(id)?;
                let i = all.iter().position(|(p, _, _)| p.as_str() == print);
                let card = cards.of_print(print)?;
                (names_card(goal, print, card) || i.is_some_and(|i| kinds[i].is_some())).then_some(card)
            })
            .collect();
        let finds = Finds {
            in_deck: &in_deck,
            in_discard: &in_discard,
            to_play,
        };
        let mut changed = false;
        for (kind, script) in kinds.iter_mut().zip(&scripts) {
            if kind.is_none() {
                *kind = script.and_then(|s| finds.kind(s));
                changed |= kind.is_some();
            }
        }
        if !changed {
            break usable_in_play(cards, state, player)
                .into_iter()
                .filter(|script| finds.kind(script).is_some())
                .collect();
        }
    };

    let mut found: Vec<(Out, Option<&Script>)> = all
        .iter()
        .zip(kinds.iter().zip(&scripts))
        .filter(|((_, _, in_deck), _)| *in_deck)
        .filter_map(|((print, card, _), (kind, script))| {
            let out = Out {
                print: (*print).clone(),
                kind: (*kind)?,
                supported: matches!(cards::status(card), Status::Supported(_)),
            };
            Some((out, *script))
        })
        .collect();
    found.sort_by_key(|(out, _)| out.kind);

    // A name already in play is never required.
    let in_play = names_in_play(cards, state, player);
    let mut required: Vec<Out> = Vec::new();
    let scripts = found
        .iter()
        .filter_map(|(_, script)| *script)
        .chain(in_play_scripts);
    for script in scripts {
        for (print, card) in list
            .iter()
            .filter_map(|(print, _)| Some((print, cards.of_print(print)?)))
        {
            let is_out = found.iter().any(|(out, _)| out.print == *print)
                || required.iter().any(|out| out.print == *print);
            if !is_out && requires(script, card, &in_play) {
                required.push(Out {
                    print: print.clone(),
                    kind: OutKind::Requirement,
                    supported: matches!(cards::status(card), Status::Supported(_)),
                });
            }
        }
    }
    let mut every: Vec<(Print, OutKind)> = all
        .iter()
        .zip(&kinds)
        .filter_map(|((print, _, _), kind)| Some(((*print).clone(), (*kind)?)))
        .collect();
    for out in &required {
        if !every.iter().any(|(print, _)| *print == out.print) {
            every.push((out.print.clone(), out.kind));
        }
    }
    let outs = Outs {
        outs: found.into_iter().map(|(out, _)| out).chain(required).collect(),
    };
    (outs, every)
}

/// The names of the player's Pokémon in play.
fn names_in_play<'c>(cards: &'c Cards, state: &State, player: Player) -> Vec<&'c str> {
    let me = &state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter_map(|pk| cards.of_print(state.print_of(*pk.stack.last()?)?))
        .map(|card| card.name.as_str())
        .collect()
}

/// Whether the hand already covers a requirement card (`print`, `card`) for every use the turn
/// has left (rule 5's thin, ticket M6a 12): no other out still in the deck requires it, and the hand
/// has at least as many copies as the uses left this turn that need it: each activated Ability
/// in play not yet used, and each of `more` (Abilities the line could still bring into play),
/// an Ability limited by name counted once.
#[allow(clippy::too_many_arguments)]
pub(super) fn hand_covers(
    cards: &Cards,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
    outs: &Outs,
    (print, card): (&str, &Card),
    more: &[(&Script, Option<&'static str>)],
) -> bool {
    let in_play = names_in_play(cards, state, player);
    let supporter_played = supporter_played_this_turn(state, cards, player);
    let given = match decklist {
        Some(list) if ability_copies => given_in_play(cards, state, player, list),
        _ => Vec::new(),
    };
    let required_by_an_out = outs
        .outs
        .iter()
        .filter(|o| o.kind != OutKind::Requirement)
        .filter_map(|o| usable_script(cards.of_print(&o.print)?, supporter_played, &given))
        .any(|script| requires(script, card, &in_play));
    if required_by_an_out {
        return false;
    }
    let mut named: Vec<&str> = Vec::new();
    let mut uses = 0;
    for &(script, name) in usable_in_play_named(cards, state, player).iter().chain(more) {
        if !requires(script, card, &in_play) {
            continue;
        }
        match name {
            Some(name) if named.contains(&name) => {}
            Some(name) => {
                named.push(name);
                uses += 1;
            }
            None => uses += 1,
        }
    }
    let me = &state.players[player as usize];
    let held = me
        .hand
        .iter()
        .filter(|&&id| state.print_of(id) == Some(print))
        .count();
    held >= uses
}

/// Whether the goal names the card: a card of an In hand or In play part's group, the Pokémon
/// of a Can attack or Energy attached part, the Energy an Energy attached part counts.
fn names_card(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InHand { cards, .. } | Goal::InPlay { cards, .. } => names(cards, print, card),
        Goal::CanAttack { pokemon, .. } => card.name == *pokemon,
        Goal::EnergyAttached { pokemon, energy, .. } => {
            card.name == *pokemon
                || match energy {
                    Some(energy) => cards::energy_provided(card) == Some(energy.as_str()),
                    None => card.kind == Kind::Energy,
                }
        }
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| names_card(g, print, card)),
    }
}

/// The script the player could use with the card drawn: an Item's, a Supporter's while the
/// turn's Supporter isn't played, a Pokémon's Ability unless a Pokémon in play gives it
/// (`given`, by its one-a-turn name).
pub(super) fn usable_script(card: &Card, supporter_played: bool, given: &[&str]) -> Option<&'static Script> {
    match &cards::of(&card.id)?.effect {
        CardEffect::Item(script) => Some(script),
        CardEffect::Supporter(script) => (!supporter_played).then_some(script),
        CardEffect::Pokemon(pokemon) => pokemon
            .ability
            .as_ref()
            .filter(|a| !a.one_per_turn_named.is_some_and(|n| given.contains(&n)))
            .map(|a| &a.script),
    }
}

/// The one-a-turn names of activated Abilities a Pokémon of the player's in play gives for
/// the rest of the turn: nothing in the decklist evolves it, and its own effects can't take
/// it out of play.
pub(super) fn given_in_play(
    cards: &Cards,
    state: &State,
    player: Player,
    list: &Contents,
) -> Vec<&'static str> {
    let me = &state.players[player as usize];
    let evolves = |name: &str| {
        list.iter()
            .filter_map(|(print, _)| cards.of_print(print))
            .any(|c| c.evolves_from.as_deref() == Some(name))
    };
    let mut given = Vec::new();
    for pk in me.active.iter().chain(&me.bench) {
        let Some(card) = pk
            .stack
            .last()
            .and_then(|&id| cards.of_print(state.print_of(id)?))
        else {
            continue;
        };
        let Some(CardEffect::Pokemon(pokemon)) = cards::of(&card.id).map(|def| &def.effect) else {
            continue;
        };
        let leaves = super::reach::scripts_of(&cards::of(&card.id).unwrap().effect)
            .iter()
            .any(|s| super::reach::takes_from_play(s));
        if let Some(ability) = &pokemon.ability
            && ability.trigger.is_none()
            && let Some(name) = ability.one_per_turn_named
            && !leaves
            && !evolves(&card.name)
        {
            given.push(name);
        }
    }
    given
}

/// The goal cards searches and recoveries could find.
struct Finds<'a> {
    in_deck: &'a [&'a Card],
    in_discard: &'a [&'a Card],
    /// The goal reads more than the hand: a search into play counts too.
    to_play: bool,
}

impl Finds<'_> {
    /// What kind of out a script makes, if any (the first kind when it is several).
    fn kind(&self, script: &Script) -> Option<OutKind> {
        script
            .costs
            .iter()
            .chain(&script.steps)
            .filter_map(|e| self.effect(e))
            .min()
    }

    fn effect(&self, effect: &Effect) -> Option<OutKind> {
        match effect {
            Effect::Search { from, filter, to, .. } => {
                let into = *to == Zone::Hand || self.to_play;
                let pool = match from {
                    Zone::Deck => (self.in_deck, OutKind::Search),
                    Zone::Discard => (self.in_discard, OutKind::Recovery),
                    _ => return None,
                };
                (into && pool.0.iter().any(|card| filter.passes(card))).then_some(pool.1)
            }
            Effect::Draw { .. } => Some(OutKind::Draw),
            Effect::When { then, .. } => self.effect(then),
            Effect::FlipCoin { heads } => heads.as_deref().and_then(|e| self.effect(e)),
            Effect::DrawUntil { .. } => Some(OutKind::Draw),
            Effect::Discard { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => None,
        }
    }
}

/// Whether the script requires this card before it can be used, read by DSL word: a cost or
/// step that discards one of its kind (a discard with a filter; a discard by count, any card,
/// requires none), or a condition that reads its name in play while none of that name is
/// (`in_play`).
fn requires(script: &Script, card: &Card, in_play: &[&str]) -> bool {
    let condition = |c: &Condition| match c {
        Condition::InPlayNamed(name) => card.name == *name && !in_play.contains(name),
        Condition::PrizesRemaining(_) | Condition::DrewCards => false,
    };
    fn effect(e: &Effect, card: &Card, condition: &dyn Fn(&Condition) -> bool) -> bool {
        match e {
            Effect::Discard { filter, .. } => !filter.is_any() && filter.passes(card),
            Effect::When { condition: c, then } => condition(c) || effect(then, card, condition),
            Effect::FlipCoin { heads } => heads.as_deref().is_some_and(|e| effect(e, card, condition)),
            Effect::Draw {
                instead: Some((c, _)),
                ..
            } => condition(c),
            Effect::Search { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::DrawUntil { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => false,
        }
    }
    script.conditions.iter().any(condition)
        || script
            .costs
            .iter()
            .chain(&script.steps)
            .any(|e| effect(e, card, &condition))
}

/// The scripts of the activated Abilities of the player's Pokémon in play that can still be
/// used this turn: that Pokémon hasn't used it, nor any Pokémon one of the same name limit.
pub(super) fn usable_in_play(cards: &Cards, state: &State, player: Player) -> Vec<&'static Script> {
    usable_in_play_named(cards, state, player)
        .into_iter()
        .map(|(script, _)| script)
        .collect()
}

/// As `usable_in_play`, each with the name its Ability is limited to once a turn by, if any.
fn usable_in_play_named(
    cards: &Cards,
    state: &State,
    player: Player,
) -> Vec<(&'static Script, Option<&'static str>)> {
    let me = &state.players[player as usize];
    let used = abilities_used_this_turn(state);
    let ability_of = |pk: &crate::game::state::Pokemon| {
        let card = cards.of_print(state.print_of(*pk.stack.last()?)?)?;
        match &cards::of(&card.id)?.effect {
            CardEffect::Pokemon(pokemon) => pokemon.ability.as_ref().filter(|a| a.trigger.is_none()),
            CardEffect::Item(_) | CardEffect::Supporter(_) => None,
        }
    };
    let in_play: Vec<_> = me.active.iter().chain(&me.bench).collect();
    let limit_used = |name: &str| {
        in_play.iter().any(|pk| {
            used.contains(&pk.stack[0]) && ability_of(pk).is_some_and(|a| a.one_per_turn_named == Some(name))
        })
    };
    in_play
        .iter()
        .filter(|pk| !used.contains(&pk.stack[0]))
        .filter_map(|pk| ability_of(pk))
        .filter(|a| !a.one_per_turn_named.is_some_and(limit_used))
        .map(|a| (&a.script, a.one_per_turn_named))
        .collect()
}
