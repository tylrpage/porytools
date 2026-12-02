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
//! Never a Stadium, an Item with a card file, a Pokémon with an Ability (activated, or
//! triggered like Meowth ex's), or a card the goal names. Inert cards are split by what the
//! decklist's searches and discards can tell apart: each card's class holds which of the
//! decklist's search and discard filters (`Filter`) it passes, so a Pokémon and an Energy stay
//! apart while a Night Stretcher or an Ultra Ball could take one and not the other, and a Basic
//! Fighting Energy apart from other Energy while Lunar Cycle could discard it.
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

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect};
use crate::engine::{Effect, Filter, Session};
use crate::game::Player;
use crate::game::action::Zone;
use crate::game::queries::supporter_played_this_turn;
use crate::game::record::Contents;

use super::Goal;
use super::reach::{
    Shufflers, hand_shufflers, names_read_in_play, reads_only_the_hand, scripts_of, shuffles_hand_effect,
};

/// More distinct search filters than this in a decklist: no inert cards.
const MAX_FILTERS: usize = 16;

/// What can make the player's cards inert, from their decklist.
pub(super) struct Inert {
    shufflers: Shufflers,
    /// Every search and discard filter in the decklist's card files.
    filters: Vec<Filter>,
    /// `names_read_in_play` of the decklist.
    read_in_play: Vec<&'static str>,
    /// Whether a Pokémon can be inert: no effect in the decklist puts one into play or
    /// evolves one from the hand.
    pokemon: bool,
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
    pub(super) fn new(cards: &Cards, goal: &Goal, decklist: Option<&Contents>) -> Option<Inert> {
        if !reads_only_the_hand(goal) {
            return None;
        }
        let list = decklist?;
        let mut filters: Vec<Filter> = Vec::new();
        let mut pokemon = true;
        for (print, _) in list {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            let scripts = cards::of(&card.id).map_or_else(Vec::new, |def| scripts_of(&def.effect));
            for effect in scripts.iter().flat_map(|s| s.costs.iter().chain(&s.steps)) {
                read(effect, &mut filters, &mut pokemon);
            }
        }
        if filters.len() > MAX_FILTERS {
            return None;
        }
        Some(Inert {
            shufflers: hand_shufflers(cards, list),
            filters,
            pokemon,
            read_in_play: names_read_in_play(cards, list),
        })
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
            Kind::Trainer => (card.trainer.as_deref() == Some("Item") || card.is_tool()) && effect.is_none(),
            Kind::Pokemon => {
                self.pokemon
                    && !self.read_in_play.contains(&card.name.as_str())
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

/// Notes what an effect means for inert cards: its search filters, and whether it puts
/// Pokémon into play or evolves one from the hand. Every kind says.
fn read(effect: &Effect, filters: &mut Vec<Filter>, pokemon: &mut bool) {
    match effect {
        Effect::Search { filter, to, .. } => {
            if *to != Zone::Hand {
                *pokemon = false;
            }
            if !filters.contains(filter) {
                filters.push(filter.clone());
            }
        }
        Effect::EvolveSkippingStage1 => *pokemon = false,
        Effect::When { then, .. } => read(then, filters, pokemon),
        Effect::FlipCoin { heads } => {
            if let Some(e) = heads {
                read(e, filters, pokemon);
            }
        }
        // Any card: counts only.
        Effect::Discard { filter, .. } if filter.is_any() => {}
        Effect::Discard { filter, .. } => {
            if !filters.contains(filter) {
                filters.push(filter.clone());
            }
        }
        Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck
        | Effect::Draw { .. }
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::SpecialCondition { .. } => {}
    }
}
