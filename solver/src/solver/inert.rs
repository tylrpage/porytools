//! Inert cards (M6 19, `docs/solver.md`, "Search"): for a goal that reads only the hand, in
//! the horizon's turn, once nothing the player may still use can shuffle their hand into the
//! deck, the cards that can't change the goal except as "some card" are one class (per what
//! searches can tell apart), as alike cards are (`key.rs`).
//!
//! **Which cards.** A card of the player's the goal doesn't name, and that is
//! - an Energy card,
//! - an Item or Pokémon Tool with no card file,
//! - a Supporter, once the player's Supporter for the turn is played (or is being played),
//! - a Pokémon with no Ability in a card file, unless an effect in the decklist puts a
//!   Pokémon into play or evolves one from the hand (Rare Candy), or reads its name in play
//!   (Lunar Cycle's "if you have Solrock in play").
//!
//! Never a Pokémon with an Ability (activated, or triggered like Meowth ex's), or a card the
//! goal names; a Stadium or an Item with a card file only as below ("Harmless Items and
//! Stadiums"). Inert cards are split by what the decklist's searches and discards can tell
//! apart: each card's class holds which of the decklist's search and discard filters
//! (`Filter`) it passes, so a Pokémon and an Energy stay apart while a Night Stretcher or an
//! Ultra Ball could take one and not the other, and a Basic Fighting Energy apart from other
//! Energy while Lunar Cycle could discard it.
//!
//! **Why it's exact.** In this state, every command that uses an inert card from the hand
//! (attaching it, benching or evolving with it, playing it as a blank Item or Tool) only moves
//! that card out of the hand, with no effect of its own: by the dominance argument
//! (`reach.rs`, "Dominance pruning"), some best line never plays one, so a position is worth
//! what it's worth with those commands left out. Without them, an inert card in the hand, the
//! deck, the discard pile or the prizes is only ever moved by other cards' effects, and the
//! engine reads it there only through:
//! - draws, and discards from the hand of any card (counts only),
//! - discards of one kind of card ("a Basic Fighting Energy card"), which read it only
//!   through their `Filter`, the same for every card of a class,
//! - searches, which read it only through their `Filter` (kinds and Pokémon properties, never
//!   a name), the same for every card of a class,
//! - nothing else: Rare Candy (which reads names and stages) and searches into play keep
//!   Pokémon out, and the goal reads only the hand, where it doesn't name them.
//!
//! So two positions that differ only by which inert cards of a class are where are worth the
//! same: the same commands up to those cards, the same chances once counted by class, the
//! same goal checks. The state only stays in it for the rest of the turn (a Supporter played
//! stays played), so a position's key says whether it holds. A command that puts an inert card
//! into play (`Keys::command`) still names its print: where it goes, the class doesn't hold.
//!
//! **Live filters** (M6 23, `SpeedUps::out_classes`): only the filters a card the player may
//! still use this turn carries split classes. A filter no such card carries is never read
//! again this turn, so it tells nothing apart. A card may still be used while a copy is
//! being played (its effect may still run), or, for an Item, a Supporter while the turn's
//! Supporter isn't played, and a Pokémon's Ability, while a copy may still reach the hand
//! (in the hand, the deck or the prizes, or the discard pile when the decklist takes cards
//! back from it); an activated Ability also from play while that Pokémon hasn't used it this
//! turn, and a triggered one from play when the decklist can put a Pokémon back into the
//! deck. Attacks never: the search doesn't attack before the goal is checked. All of these
//! only end during the turn, so the classes only merge further.
//!
//! **Harmless Items and Stadiums** (M6 23, with live filters; by effect since M6 33): an Item
//! whose effects are all harmless (`harmless_effect`: none can move a card between zones, so
//! switching an Active, a Special Condition, more damage this turn, a deck shuffle alone),
//! while nothing in the decklist takes cards back from the discard pile, and, with nothing
//! taking cards back either, a Stadium (the engine runs no Stadium's effects yet: one with a
//! card file must say what it can touch here). Leave such a play out of a line, and any
//! Retreat after it: Retreat only changes the Active and discards Energy, and nothing takes it
//! back. Every other later command stays legal (benching, Abilities and searches don't read
//! which Pokémon is Active or what damage is to come; a Stadium played this turn only stops
//! another), and what the play changed is read only by attacks, which the search doesn't make
//! before the goal is checked, or, for a deck shuffle, by draws, where leaving it out keeps
//! whatever the player knew of the deck's order (knowing more never lowers a value). So the
//! dominance argument above holds for them too.

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect};
use crate::engine::{Effect, Filter, Session};
use crate::game::action::Zone;
use crate::game::queries::{abilities_used_this_turn, supporter_played_this_turn};
use crate::game::record::Contents;
use crate::game::{Player, Print, State};

use super::Goal;
use super::reach::{
    Shufflers, hand_shufflers, names_read_in_play, reads_only_the_hand, shuffles_hand_effect,
};

/// More distinct search filters than this in a decklist: no inert cards.
const MAX_FILTERS: usize = 16;

/// What can make the player's cards inert, from their decklist.
pub(super) struct Inert {
    shufflers: Shufflers,
    /// Every search and discard filter in the decklist's card files.
    filters: Vec<Filter>,
    /// With live filters (`SpeedUps::out_classes`): for each filter, the cards that carry
    /// it; without, none.
    carriers: Option<Vec<Vec<Carrier>>>,
    /// The decklist's prints and copies.
    list: Contents,
    /// An effect in the decklist takes cards back from the discard pile.
    recovers: bool,
    /// An effect in the decklist puts a Pokémon in play back into the deck.
    returns_pokemon: bool,
    /// `names_read_in_play` of the decklist.
    read_in_play: Vec<String>,
    /// Whether a Pokémon can be inert: no effect in the decklist puts one into play or
    /// evolves one from the hand.
    pokemon: bool,
}

/// A card carrying a filter, and how the player would use it.
#[derive(Clone, Debug)]
struct Carrier {
    print: Print,
    by: Use,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Item,
    Supporter,
    /// A Pokémon's Ability: triggered (by benching it from the hand), or activated, and
    /// whether once per turn.
    Ability {
        triggered: bool,
        once_per_turn: bool,
    },
    Attack,
}

/// What a print can be inert as.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum InertAs {
    Never,
    /// Inert, with this signature (the filters it passes).
    Always(u32),
    /// A Supporter: inert once the turn's Supporter is played.
    OnceSupporterPlayed(u32),
}

impl Inert {
    /// For this goal and decklist; `None` when no card can be inert (the goal reads more than
    /// the hand, or the decklist isn't known).
    /// With `live_filters`, only filters a usable card carries split classes ("Live filters").
    pub(super) fn new(
        cards: &Cards,
        goal: &Goal,
        decklist: Option<&Contents>,
        live_filters: bool,
    ) -> Option<Inert> {
        if !reads_only_the_hand(goal) {
            return None;
        }
        let list = decklist?;
        let mut filters: Vec<Filter> = Vec::new();
        let mut carriers: Vec<Vec<Carrier>> = Vec::new();
        let mut pokemon = true;
        let (mut recovers, mut returns_pokemon) = (false, false);
        for (print, _) in list {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            let Some(def) = cards::of(&card.id) else {
                continue;
            };
            for (script, by) in uses(&def.effect) {
                for effect in script.costs.iter().chain(&script.steps) {
                    let mut read_here = Vec::new();
                    read(effect, &mut filters, &mut read_here, &mut pokemon);
                    recovers |= takes_back(effect);
                    returns_pokemon |= matches!(effect, Effect::ShuffleThisPokemonIntoDeck);
                    carriers.resize_with(filters.len(), Vec::new);
                    for i in read_here {
                        if !carriers[i].iter().any(|c| c.print == *print && c.by == by) {
                            carriers[i].push(Carrier {
                                print: print.clone(),
                                by,
                            });
                        }
                    }
                }
            }
        }
        if filters.len() > MAX_FILTERS {
            return None;
        }
        Some(Inert {
            shufflers: hand_shufflers(cards, list),
            filters,
            carriers: live_filters.then_some(carriers),
            list: list.clone(),
            recovers,
            returns_pokemon,
            pokemon,
            read_in_play: names_read_in_play(cards, list),
        })
    }

    /// The filters that still split classes, as a mask over the signatures' bits: every one
    /// without live filters, else those a card the player may still use carries.
    pub(super) fn live(&self, s: &Session, cards: &Cards, player: Player) -> u32 {
        let Some(carriers) = &self.carriers else {
            return u32::MAX;
        };
        let state = s.state();
        let me = &state.players[player as usize];
        let supporter_spent = supporter_spent_or_playing(state, cards, player);
        let mut used: Option<Vec<crate::game::Id>> = None;
        let mut mask = 0u32;
        for (i, of) in carriers.iter().enumerate() {
            let live = of.iter().any(|c| {
                if me
                    .pending
                    .iter()
                    .any(|&id| state.print_of(id) == Some(c.print.as_str()))
                {
                    return true;
                }
                match c.by {
                    Use::Attack => false,
                    Use::Supporter if supporter_spent => false,
                    Use::Item | Use::Supporter => self.may_reach_hand(state, player, &c.print),
                    Use::Ability {
                        triggered,
                        once_per_turn,
                    } => {
                        if self.may_reach_hand(state, player, &c.print) {
                            return true;
                        }
                        let in_play = me.active.iter().chain(&me.bench).filter(|pk| {
                            pk.stack.last().and_then(|&id| state.print_of(id)) == Some(c.print.as_str())
                        });
                        if triggered {
                            return self.returns_pokemon && in_play.count() > 0;
                        }
                        let used = used.get_or_insert_with(|| abilities_used_this_turn(state));
                        in_play
                            .into_iter()
                            .any(|pk| !once_per_turn || !used.contains(&pk.stack[0]))
                    }
                }
            });
            if live {
                mask |= 1 << i;
            }
        }
        mask
    }

    /// Whether a copy of the print may still reach the player's hand this turn: one isn't in
    /// play, the Lost Zone, a prize they know, or the discard pile (unless the decklist takes
    /// cards back from it).
    fn may_reach_hand(&self, state: &State, player: Player, print: &str) -> bool {
        let me = &state.players[player as usize];
        let copies = self.list.iter().find(|(p, _)| p == print).map_or(0, |(_, n)| *n) as usize;
        let count = |ids: &[crate::game::Id]| {
            ids.iter()
                .filter(|&&id| state.print_of(id) == Some(print))
                .count()
        };
        let mut gone = count(&me.lost_zone) + count(&me.prizes);
        if !self.recovers {
            gone += count(&me.discard);
        }
        for pk in me.active.iter().chain(&me.bench) {
            gone += count(&pk.stack) + count(&pk.attached);
        }
        copies > gone
    }

    /// Whether an Item's effects can't touch a goal in the hand ("Harmless Items"): every one
    /// is harmless, while nothing in the decklist takes cards back from the discard pile.
    fn harmless(&self, script: &crate::cards::Script) -> bool {
        !self.recovers && harmless_script(script)
    }

    /// Whether nothing the player may still use this turn can shuffle their hand into the
    /// deck: no Item or Pokémon of theirs can, and no Supporter can or theirs is spent (played,
    /// or being played with no shuffle left in its effect).
    pub(super) fn settled(&self, s: &Session, cards: &Cards, player: Player) -> bool {
        if self.shufflers.item || self.shufflers.pokemon {
            return false;
        }
        !self.shufflers.supporter || supporter_spent(s, cards, player)
    }

    /// What a card of the player's can be inert as, for the goal.
    pub(super) fn of(&self, goal: &Goal, print: &str, card: &Card) -> InertAs {
        if goal.may_tell_apart(print, card) {
            return InertAs::Never;
        }
        let signature = self
            .filters
            .iter()
            .enumerate()
            .filter(|(_, f)| f.passes(card))
            .fold(0u32, |sig, (i, _)| sig | (1 << i));
        let effect = cards::of(&card.id).map(|def| &def.effect);
        let inert = match card.kind {
            Kind::Energy => true,
            Kind::Trainer if card.is_supporter() => return InertAs::OnceSupporterPlayed(signature),
            Kind::Trainer if card.is_stadium() => self.carriers.is_some() && !self.recovers,
            Kind::Trainer => {
                (card.trainer.as_deref() == Some("Item") || card.is_tool())
                    && match effect {
                        None => true,
                        Some(CardEffect::Item(script)) => self.carriers.is_some() && self.harmless(script),
                        Some(_) => false,
                    }
            }
            Kind::Pokemon => {
                self.pokemon
                    && !self.read_in_play.contains(&card.name)
                    && match effect {
                        None => true,
                        Some(CardEffect::Pokemon(p)) => p.ability.is_none(),
                        Some(CardEffect::Item(_) | CardEffect::Supporter(_)) => false,
                    }
            }
        };
        if inert {
            InertAs::Always(signature)
        } else {
            InertAs::Never
        }
    }
}

/// Whether every effect of the script is harmless (`harmless_effect`).
pub(super) fn harmless_script(script: &crate::cards::Script) -> bool {
    script.costs.iter().chain(&script.steps).all(harmless_effect)
}

/// Whether an effect is harmless for a goal in the hand (owner, 2026-12-03): it can't move a
/// card between zones (draw, search, discard, shuffle the hand or a Pokémon into the deck,
/// put a card into play, take one back from the discard pile). Effects on damage, switching
/// an Active, Special Conditions and a deck shuffle alone are harmless. Every kind says, so a
/// new kind isn't harmless until it is classified here.
pub(super) fn harmless_effect(e: &Effect) -> bool {
    match e {
        Effect::SwitchActive { .. }
        | Effect::SpecialCondition { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::ShuffleDeck => true,
        Effect::When { then, .. } => harmless_effect(then),
        Effect::FlipCoin { heads } => heads.as_deref().is_none_or(harmless_effect),
        Effect::Search { .. }
        | Effect::Discard { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::EvolveSkippingStage1
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::DrawUntil { .. }
        | Effect::DrawFor { .. }
        | Effect::Attach { .. }
        | Effect::Devolve { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Unclassified => false,
    }
}

/// The player's Supporter for the turn is played, or is being played.
pub(super) fn supporter_spent_or_playing(state: &State, cards: &Cards, player: Player) -> bool {
    supporter_played_this_turn(state, cards, player)
        || state.players[player as usize].pending.iter().any(|&id| {
            state
                .print_of(id)
                .and_then(|print| cards.of_print(print))
                .is_some_and(|card| card.is_supporter())
        })
}

/// A card file's scripts with how the player would use each.
fn uses(effect: &'static CardEffect) -> Vec<(&'static crate::cards::Script, Use)> {
    match effect {
        CardEffect::Item(script) => vec![(script, Use::Item)],
        CardEffect::Supporter(script) => vec![(script, Use::Supporter)],
        CardEffect::Pokemon(p) => p
            .ability
            .iter()
            .map(|a| {
                let by = Use::Ability {
                    triggered: a.trigger.is_some(),
                    once_per_turn: a.once_per_turn,
                };
                (&a.script, by)
            })
            .chain(p.attacks.iter().map(|(_, script)| (script, Use::Attack)))
            .collect(),
    }
}

/// Whether the effect takes cards from the discard pile.
fn takes_back(effect: &Effect) -> bool {
    match effect {
        Effect::Search { from, .. } | Effect::Attach { from, .. } => *from == Zone::Discard,
        Effect::When { then, .. } => takes_back(then),
        Effect::FlipCoin { heads } => heads.as_deref().is_some_and(takes_back),
        Effect::DrawFor { .. }
        | Effect::Devolve { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Discard { .. }
        | Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::EvolveSkippingStage1
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::DrawUntil { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Unclassified
        | Effect::SpecialCondition { .. } => false,
    }
}

/// The player's Supporter for the turn is played, or is being played with no shuffle of the
/// hand left in its effect.
fn supporter_spent(s: &Session, cards: &Cards, player: Player) -> bool {
    let state = s.state();
    if supporter_played_this_turn(state, cards, player) {
        return true;
    }
    let playing = state.players[player as usize].pending.iter().any(|&id| {
        state
            .print_of(id)
            .and_then(|print| cards.of_print(print))
            .is_some_and(|card| card.is_supporter())
    });
    playing && !s.effects_ahead().any(shuffles_hand_effect)
}

/// Notes what an effect means for inert cards: its search and discard filters (each one's
/// index in `read_here`), and whether it puts Pokémon into play or evolves one from the hand.
/// Every kind says.
fn read(effect: &Effect, filters: &mut Vec<Filter>, read_here: &mut Vec<usize>, pokemon: &mut bool) {
    let mut note = |filter: &Filter, filters: &mut Vec<Filter>| {
        let i = match filters.iter().position(|f| f == filter) {
            Some(i) => i,
            None => {
                filters.push(filter.clone());
                filters.len() - 1
            }
        };
        read_here.push(i);
    };
    match effect {
        Effect::Search { filter, to, .. } => {
            if *to != Zone::Hand {
                *pokemon = false;
            }
            note(filter, filters);
        }
        // Evolution cards from play back to the hand.
        Effect::EvolveSkippingStage1 | Effect::Devolve { .. } => *pokemon = false,
        Effect::Attach { filter, .. } => note(filter, filters),
        Effect::When { then, .. } => read(then, filters, read_here, pokemon),
        Effect::FlipCoin { heads } => {
            if let Some(e) = heads {
                read(e, filters, read_here, pokemon);
            }
        }
        // Any card: counts only.
        Effect::Discard { filter, .. } if filter.is_any() => {}
        Effect::Discard { filter, .. } => note(filter, filters),
        Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::DrawUntil { .. }
        | Effect::DrawFor { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Unclassified
        | Effect::SpecialCondition { .. } => {}
    }
}
