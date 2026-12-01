//! What the goal can still become (M6 11, `docs/solver.md`, "Search"): early exit, the
//! dominance pruning it gives, and the hints that order the search. All of it only changes how
//! much is searched, never an answer.
//!
//! **Early exit.** A position from which no line can reach the goal is worth 0, so it isn't
//! searched, and a command leading there is skipped (it can't do better than one already
//! tried). Each goal part says whether it may still hold at the end of the turn: an over-
//! estimate, so "no" is certain. A part with no check of its own answers "yes", so new goal
//! parts plug in safely. An In hand part that doesn't hold now needs both:
//! - enough copies left outside the hand (the decklist's, less known prizes and the Lost
//!   Zone: before the goal is checked nothing takes a prize or leaves the Lost Zone), and
//! - a way for a card of the group to reach the hand this turn: a card the player can still
//!   use (an Item in hand, a Supporter in hand while none is played this turn, any Pokémon in
//!   hand or in play with an Ability) whose effects draw, search a card of the group into the
//!   hand, or bring Pokémon into play from the deck (which may have an Ability that does).
//!   Without one, the hand only loses cards for the rest of the turn: only effects of cards
//!   the player uses move cards, every engine `Effect` that puts a card into the hand is a
//!   draw or a search into the hand, and attacks don't count (the goal is checked before an
//!   attack). The matches on `CardEffect` and `Effect` list every kind, so a new kind must
//!   say what it does here.
//!
//! **Dominance pruning.** For a goal that reads only the hand (In hand parts), while no card
//! the player may still use can shuffle their hand into the deck, a command that only moves a
//! card the goal doesn't name from the hand to somewhere else, with no effect of its own, is
//! skipped: playing an Item or Tool with no card file, benching a Basic or evolving with a
//! card that has no Ability in a card file, attaching an Energy. Why it can't do better than
//! the other commands: take any line that plays such a card and leave that command out. The
//! card stays in the hand instead; every later command is still legal (a hand with one more
//! card offers every choice it did, the Bench has as much room, nothing reads the card where
//! it went), every chance is the same (the deck is the same), and the goal ends the same,
//! since it doesn't name the card and reads nothing but the hand. Only shuffling the hand into
//! the deck would tell the two apart, which is why the rule waits until nothing can. Some
//! line that never plays such a card is as good as any other, so the best line is among the
//! others.
//!
//! **Hints.** Commands that use a card that can bring a goal card to the hand are tried
//! first, so a line that reaches the goal for sure (which ends a position's search) tends to
//! come sooner.

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Command, Effect, Trigger};
use crate::game::action::Zone;
use crate::game::queries::supporter_played_this_turn;
use crate::game::record::Contents;
use crate::game::{Id, Player, State};

use super::{CardGroup, Goal};

impl Goal {
    /// Whether the goal may tell this card apart from others of its kind: it names the
    /// card's name or print. A part that doesn't say answers yes.
    pub(super) fn may_tell_apart(&self, print: &str, card: &Card) -> bool {
        #[allow(unreachable_patterns)]
        match self {
            Goal::InHand { cards, .. } | Goal::InPlay { cards, .. } => names(cards, print, card),
            Goal::CanAttack { pokemon, .. } => card.name == *pokemon,
            Goal::EnergyAttached { pokemon, .. } => card.name == *pokemon || card.kind == Kind::Energy,
            Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| g.may_tell_apart(print, card)),
            _ => true,
        }
    }
}

fn names(group: &CardGroup, print: &str, card: &Card) -> bool {
    group.names.contains(&card.name) || group.prints.iter().any(|p| p == print)
}

/// How a card can bring cards to the hand.
#[derive(Clone, Copy, Default)]
struct Reach {
    /// Draws, or brings Pokémon into play from the deck: any card.
    any: bool,
}

pub(super) struct Reacher<'a> {
    cards: &'a Cards,
    player: Player,
    /// The player's decklist, when the record knows it.
    decklist: Option<Contents>,
    /// Which kinds of the player's cards can shuffle their hand into the deck, or (Pokémon)
    /// have a trigger other than being benched from the hand (`None`: the decklist isn't
    /// known, so always assume one can).
    shufflers: Option<Shufflers>,
}

/// Kinds of the player's cards whose effects shuffle the hand into the deck.
#[derive(Clone, Copy, Default)]
struct Shufflers {
    item: bool,
    supporter: bool,
    pokemon: bool,
}

impl<'a> Reacher<'a> {
    pub(super) fn new(cards: &'a Cards, player: Player, decklist: Option<Contents>) -> Reacher<'a> {
        let shufflers = decklist.as_ref().map(|list| {
            let mut found = Shufflers::default();
            for (print, _) in list {
                let Some(card) = cards.of_print(print) else {
                    continue;
                };
                match cards::of(&card.id).map(|def| &def.effect) {
                    None => {}
                    Some(CardEffect::Item(script)) => found.item |= shuffles_hand(script),
                    Some(CardEffect::Supporter(script)) => found.supporter |= shuffles_hand(script),
                    Some(CardEffect::Pokemon(pokemon)) => {
                        found.pokemon |= pokemon.ability.as_ref().is_some_and(|a| {
                            // A trigger other than being benched from the hand might fire on a
                            // card moving from the hand: then the rule doesn't hold.
                            let other_trigger = match a.trigger {
                                None | Some(Trigger::PlayedFromHandToBench) => false,
                            };
                            other_trigger || shuffles_hand(&a.script)
                        })
                    }
                }
            }
            found
        });
        Reacher {
            cards,
            player,
            decklist,
            shufflers,
        }
    }

    /// Whether the command can't do better than the player's other commands here (see
    /// "Dominance pruning"): it only moves a card the goal doesn't name from the hand.
    pub(super) fn dominated(&self, goal: &Goal, state: &State, command: &Command) -> bool {
        if !reads_only_the_hand(goal) {
            return false;
        }
        let Some(shufflers) = self.shufflers else {
            return false;
        };
        if shufflers.item
            || shufflers.pokemon
            || (shufflers.supporter && !supporter_played_this_turn(state, self.cards, self.player))
        {
            return false;
        }
        let card = match *command {
            Command::PlayCard { card } | Command::PlayBasic { card } | Command::Evolve { card, .. } => card,
            Command::AttachEnergy { card, .. } => card,
            Command::PlaceStart { .. }
            | Command::Retreat { .. }
            | Command::UseAbility { .. }
            | Command::Attack { .. }
            | Command::EndTurn => return false,
        };
        let Some(print) = state.print_of(card) else {
            return false;
        };
        let Some(data) = self.cards.of_print(print) else {
            return false;
        };
        if goal.may_tell_apart(print, data) {
            return false;
        }
        let effect = cards::of(&data.id).map(|def| &def.effect);
        match command {
            Command::PlayCard { .. } => {
                (data.trainer.as_deref() == Some("Item") || data.is_tool()) && effect.is_none()
            }
            Command::PlayBasic { .. } | Command::Evolve { .. } => match effect {
                None => true,
                Some(CardEffect::Pokemon(pokemon)) => pokemon.ability.is_none(),
                Some(CardEffect::Item(_) | CardEffect::Supporter(_)) => false,
            },
            Command::AttachEnergy { .. } => true,
            _ => false,
        }
    }

    /// Whether `goal` may still hold at the end of the turn from this position (`false` is
    /// certain).
    pub(super) fn possible(&self, goal: &Goal, state: &State) -> bool {
        #[allow(unreachable_patterns)]
        match goal {
            Goal::InHand { cards, at_least } => self.in_hand_possible(cards, *at_least, state),
            Goal::And { parts } => parts.iter().all(|g| self.possible(g, state)),
            Goal::Or { parts } => parts.iter().any(|g| self.possible(g, state)),
            // No sharp check yet: possible.
            Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => true,
            _ => true,
        }
    }

    fn in_group(&self, group: &CardGroup, state: &State, id: Id) -> bool {
        state
            .print_of(id)
            .and_then(|print| Some((print, self.cards.of_print(print)?)))
            .is_some_and(|(print, card)| names(group, print, card))
    }

    fn in_hand_possible(&self, group: &CardGroup, at_least: u32, state: &State) -> bool {
        let me = &state.players[self.player as usize];
        let count = |ids: &[Id]| ids.iter().filter(|&&id| self.in_group(group, state, id)).count() as u32;
        if count(&me.hand) >= at_least {
            return true;
        }
        let Some(decklist) = &self.decklist else {
            return true;
        };
        let copies: u32 = decklist
            .iter()
            .filter(|(print, _)| self.cards.of_print(print).is_some_and(|c| names(group, print, c)))
            .map(|(_, n)| n)
            .sum();
        // The opponent's cards never count for the player's hand.
        if copies.saturating_sub(count(&me.prizes) + count(&me.lost_zone)) < at_least {
            return false;
        }
        self.can_bring(group, state)
    }

    /// Whether a card the player can still use may bring a card of the group to the hand.
    fn can_bring(&self, group: &CardGroup, state: &State) -> bool {
        let me = &state.players[self.player as usize];
        let supporter_used = supporter_played_this_turn(state, self.cards, self.player);
        let group_cards: Vec<&Card> = self
            .decklist
            .iter()
            .flatten()
            .filter_map(|(print, _)| self.cards.of_print(print).filter(|c| names(group, print, c)))
            .collect();
        let brings = |script: &Script| {
            let mut reach = Reach::default();
            let found = script
                .costs
                .iter()
                .chain(&script.steps)
                .any(|effect| effect_brings(effect, &group_cards, &mut reach));
            found || reach.any
        };
        let in_hand = me.hand.iter().any(|&id| {
            let Some(card) = self.card(state, id) else {
                return false;
            };
            match cards::of(&card.id).map(|def| &def.effect) {
                None => false,
                Some(CardEffect::Item(script)) => brings(script),
                Some(CardEffect::Supporter(script)) => !supporter_used && brings(script),
                Some(CardEffect::Pokemon(pokemon)) => {
                    pokemon.ability.as_ref().is_some_and(|a| brings(&a.script))
                }
            }
        });
        in_hand
            || me.active.iter().chain(&me.bench).any(|pk| {
                pk.stack.iter().any(|&id| {
                    self.card(state, id)
                        .and_then(|card| cards::of(&card.id))
                        .is_some_and(|def| match &def.effect {
                            CardEffect::Pokemon(pokemon) => {
                                pokemon.ability.as_ref().is_some_and(|a| brings(&a.script))
                            }
                            CardEffect::Item(_) | CardEffect::Supporter(_) => false,
                        })
                })
            })
    }

    fn card(&self, state: &State, id: Id) -> Option<&'a Card> {
        self.cards.of_print(state.print_of(id)?)
    }

    /// A hint: how promising a command is (higher first). Using a card whose effects may
    /// bring a card to the hand comes first, then other cards, then attaching and retreating.
    pub(super) fn hint(&self, state: &State, command: &Command) -> u8 {
        let card_of = |id: Id| self.card(state, id);
        let script_brings = |card: &Card| match cards::of(&card.id).map(|def| &def.effect) {
            Some(CardEffect::Item(script) | CardEffect::Supporter(script)) => draws_or_searches(script),
            Some(CardEffect::Pokemon(pokemon)) => pokemon
                .ability
                .as_ref()
                .is_some_and(|a| draws_or_searches(&a.script)),
            None => false,
        };
        match command {
            Command::PlayCard { card } | Command::PlayBasic { card } | Command::Evolve { card, .. } => {
                match card_of(*card) {
                    Some(c) if script_brings(c) => 3,
                    Some(c) if c.kind == Kind::Pokemon => 2,
                    _ => 1,
                }
            }
            Command::UseAbility { pokemon } => {
                let top = state.players[self.player as usize]
                    .active
                    .iter()
                    .chain(&state.players[self.player as usize].bench)
                    .find(|pk| pk.stack.contains(pokemon))
                    .and_then(|pk| pk.stack.last().copied());
                if top.and_then(card_of).is_some_and(script_brings) {
                    3
                } else {
                    1
                }
            }
            Command::AttachEnergy { .. } | Command::Retreat { .. } => 0,
            Command::PlaceStart { .. } | Command::Attack { .. } | Command::EndTurn => 0,
        }
    }
}

/// Whether the goal reads nothing but the player's hand (a part that doesn't say: no).
fn reads_only_the_hand(goal: &Goal) -> bool {
    #[allow(unreachable_patterns)]
    match goal {
        Goal::InHand { .. } => true,
        Goal::And { parts } | Goal::Or { parts } => parts.iter().all(reads_only_the_hand),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => false,
        _ => false,
    }
}

/// Whether the script shuffles the hand into the deck.
fn shuffles_hand(script: &Script) -> bool {
    fn effect(e: &Effect) -> bool {
        match e {
            Effect::ShuffleHandIntoDeck => true,
            Effect::When { then, .. } => effect(then),
            Effect::FlipCoin { heads } => heads.as_deref().is_some_and(effect),
            Effect::Discard { .. }
            | Effect::Search { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::SpecialCondition { .. } => false,
        }
    }
    script.costs.iter().chain(&script.steps).any(effect)
}

/// Whether the script has an effect that draws or searches.
fn draws_or_searches(script: &Script) -> bool {
    let mut reach = Reach::default();
    let found = script
        .costs
        .iter()
        .chain(&script.steps)
        .any(|effect| effect_brings(effect, &[], &mut reach));
    found || reach.any
}

/// Whether the effect can put one of `group` (their cards) into the hand; draws and bringing
/// Pokémon into play from the deck set `reach.any` (they may bring anything).
fn effect_brings(effect: &Effect, group: &[&Card], reach: &mut Reach) -> bool {
    match effect {
        Effect::Draw { .. } => {
            reach.any = true;
            false
        }
        Effect::Search { filter, to, .. } => match to {
            Zone::Hand => group.iter().any(|card| filter.passes(card)),
            // Into play (the Bench): a Pokémon there may have an Ability that does.
            _ => {
                reach.any = true;
                false
            }
        },
        Effect::When { then, .. } => effect_brings(then, group, reach),
        Effect::FlipCoin { heads } => heads.as_ref().is_some_and(|e| effect_brings(e, group, reach)),
        Effect::Discard { .. }
        | Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck
        | Effect::EvolveSkippingStage1
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::SpecialCondition { .. } => false,
    }
}
