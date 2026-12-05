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
//!   Zone: before the goal is checked nothing takes a prize or leaves the Lost Zone; less the
//!   discard pile when no effect in the decklist takes a card from it, and the cards in play
//!   when none puts one back in the hand or deck), and
//! - a way for a card of the group to reach the hand this turn: a card the player can still
//!   use (an Item in hand, a Supporter in hand while none is played this turn, any Pokémon in
//!   hand or in play with an Ability) whose effects draw, search a card of the group into the
//!   hand, search into the hand a Pokémon with an Ability (benched, it may use it) or an
//!   Item or Supporter that draws or searches (Meowth ex finding Lillie's Determination), or bring
//!   Pokémon into play from the deck (which may have an Ability that does).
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
//! card that has no Ability in a card file and whose name no effect in the decklist reads in
//! play (Lunar Cycle's "if you have Solrock in play"), attaching an Energy. Why it can't do better than
//! the other commands: take any line that plays such a card and leave that command out. The
//! card stays in the hand instead; every later command is still legal (a hand with one more
//! card offers every choice it did, the Bench has as much room, nothing reads the card where
//! it went), every chance is the same (the deck is the same), and the goal ends the same,
//! since it doesn't name the card and reads nothing but the hand. Only shuffling the hand into
//! the deck, or an effect that reads the hand's size ("draw until you have 6 cards"), would
//! tell the two apart, which is why the rule waits until nothing can (`shuffles_hand_effect`
//! counts both). Some
//! line that never plays such a card is as good as any other, so the best line is among the
//! others.
//!
//! In the horizon's turn only: in a turn before it, a Basic benched now could evolve later
//! into a Pokémon with an Ability, or be the one left when Checkup Knocks Out the Active.
//! Except in a search from the setup when no card in the decklist has a card file (M6 15):
//! then nothing has an effect and nothing damages a Pokémon (the opponent is passive from the
//! start), so the argument holds in every turn, for the setup's Bench too (placing the same
//! Active with nothing on the Bench is always allowed).
//!
//! **Hints.** Commands that use a card that can bring a goal card to the hand are tried
//! first, so a line that reaches the goal for sure (which ends a position's search) tends to
//! come sooner.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Command, Condition, Effect, Filter, Trigger, Whose};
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

/// A card file's scripts: an Item's or Supporter's, or a Pokémon's Ability and attacks.
pub(super) fn scripts_of(effect: &'static CardEffect) -> Vec<&'static Script> {
    match effect {
        CardEffect::Item(script) | CardEffect::Supporter(script) => vec![script],
        CardEffect::Pokemon(p) => p
            .ability
            .iter()
            .map(|a| &a.script)
            .chain(p.attacks.iter().map(|(_, script)| script))
            .collect(),
    }
}

/// The names of Pokémon the decklist's effects read in play ("if you have Solrock in play").
/// Putting one into play can let a card be used, so it's never a play that only moves a card
/// out of the hand.
pub(super) fn names_read_in_play(cards: &Cards, list: &Contents) -> Vec<String> {
    fn read(condition: &Condition, names: &mut Vec<String>) {
        match *condition {
            Condition::InPlayNamed(name) => names.push(name.to_string()),
            Condition::PrizesRemaining(_)
            | Condition::PrizesAtMost { .. }
            | Condition::DrewCards
            | Condition::PutAnyInDeck => {}
        }
    }
    // `kinds`: filters an effect reads Pokémon in play by (Wondrous Patch's "Benched Psychic
    // Pokémon"); every name in the decklist that passes one counts as read.
    fn effect(e: &Effect, names: &mut Vec<String>, kinds: &mut Vec<Filter>) {
        match e {
            Effect::When { condition, then } => {
                read(condition, names);
                effect(then, names, kinds);
            }
            Effect::Draw {
                instead: Some((condition, _)),
                ..
            } => read(condition, names),
            Effect::FlipCoin { heads: Some(heads) } => effect(heads, names, kinds),
            Effect::Attach { onto: filter, .. } | Effect::Devolve { filter } => kinds.push(filter.clone()),
            Effect::DrawFor { .. } | Effect::HandToDeckBottom { .. } | Effect::OpponentDraws { .. } => {}
            Effect::Discard { .. }
            | Effect::Search { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::DrawUntil { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. }
            | Effect::FlipCoin { .. } => {}
        }
    }
    let mut names = Vec::new();
    let mut kinds = Vec::new();
    for (print, _) in list {
        let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
            continue;
        };
        for script in scripts_of(&def.effect) {
            script.conditions.iter().for_each(|c| read(c, &mut names));
            script
                .costs
                .iter()
                .chain(&script.steps)
                .for_each(|e| effect(e, &mut names, &mut kinds));
        }
    }
    for (print, _) in list {
        if let Some(card) = cards.of_print(print)
            && kinds.iter().any(|f| f.passes(card))
        {
            names.push(card.name.clone());
        }
    }
    names.sort_unstable();
    names.dedup();
    names
}

pub(super) fn names(group: &CardGroup, print: &str, card: &Card) -> bool {
    group.names.contains(&card.name) || group.prints.iter().any(|p| p == print)
}

/// How a card can bring cards to the hand.
#[derive(Clone, Copy, Default)]
struct Reach {
    /// Draws, or brings Pokémon into play from the deck: any card.
    any: bool,
}

pub(super) struct Reacher<'a> {
    pub(super) cards: &'a Cards,
    pub(super) player: Player,
    /// The player's decklist, when the record knows it.
    pub(super) decklist: Option<Contents>,
    /// Which kinds of the player's cards can shuffle their hand into the deck, or (Pokémon)
    /// have a trigger other than being benched from the hand (`None`: the decklist isn't
    /// known, so always assume one can).
    shufflers: Option<Shufflers>,
    /// Where the decklist's effects can take cards back from (`None`: anywhere).
    pub(super) returns: Returns,
    /// The decklist is known and no card in it has a card file.
    blank: bool,
    /// A card in the decklist may put cards into the deck (`true` when it isn't known).
    fills_deck: bool,
    /// A card in the decklist may take a Pokémon out of play (`true` when it isn't known):
    /// then a Benched Pokémon may be the one promoted instead of losing.
    leaves_play: bool,
    /// `names_read_in_play` of the decklist.
    read_in_play: Vec<String>,
    /// The most Energy the decklist's card files can attach in a turn (`u32::MAX`: no most,
    /// or the decklist isn't known).
    pub(super) attach_most: u32,
    /// Each card's rank for hints (`script_rank`) by card id, for the search's one goal.
    ranks: RefCell<HashMap<&'a str, u8>>,
}

/// Whether any of the decklist's effects can take a card out of the discard pile, or a card
/// in play back to the hand or the deck. If not, a card there stays there for the turn.
#[derive(Clone, Copy)]
pub(super) struct Returns {
    pub(super) discard: bool,
    pub(super) play: bool,
}

impl Returns {
    fn of(cards: &Cards, list: &Contents) -> Returns {
        let mut found = Returns {
            discard: false,
            play: false,
        };
        for (print, _) in list {
            let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
                continue;
            };
            for effect in scripts_of(&def.effect)
                .iter()
                .flat_map(|s| s.costs.iter().chain(&s.steps))
            {
                found.read(effect);
            }
        }
        found
    }

    fn read(&mut self, effect: &Effect) {
        match effect {
            Effect::Search { from, .. } => match from {
                Zone::Deck => {}
                Zone::Discard => self.discard = true,
                _ => {
                    self.discard = true;
                    self.play = true;
                }
            },
            Effect::Attach { from, .. } => match from {
                Zone::Discard => self.discard = true,
                _ => {
                    self.discard = true;
                    self.play = true;
                }
            },
            // Evolution cards from play back to the hand.
            Effect::ShuffleThisPokemonIntoDeck | Effect::Devolve { .. } => self.play = true,
            Effect::When { then, .. } => self.read(then),
            Effect::FlipCoin { heads } => {
                if let Some(e) = heads {
                    self.read(e);
                }
            }
            Effect::Discard { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::DrawUntil { .. }
            | Effect::DrawFor { .. }
            | Effect::HandToDeckBottom { .. }
            | Effect::OpponentDraws { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => {}
        }
    }
}

/// Kinds of the player's cards whose effects shuffle the hand into the deck (Pokémon: or
/// have a trigger other than being benched from the hand).
#[derive(Clone, Copy, Default)]
pub(super) struct Shufflers {
    pub(super) item: bool,
    pub(super) supporter: bool,
    pub(super) pokemon: bool,
}

/// Which kinds of the decklist's cards can shuffle the hand into the deck.
pub(super) fn hand_shufflers(cards: &Cards, list: &Contents) -> Shufflers {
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
                        Some(Trigger::PlayedFromHandToEvolve) => true,
                    };
                    other_trigger || shuffles_hand(&a.script)
                })
            }
        }
    }
    found
}

impl<'a> Reacher<'a> {
    pub(super) fn new(cards: &'a Cards, player: Player, decklist: Option<Contents>) -> Reacher<'a> {
        let shufflers = decklist.as_ref().map(|list| hand_shufflers(cards, list));
        let returns = decklist.as_ref().map_or(
            Returns {
                discard: true,
                play: true,
            },
            |list| Returns::of(cards, list),
        );
        let effects: Option<Vec<&CardEffect>> = decklist.as_ref().map(|list| {
            list.iter()
                .filter_map(|(print, _)| cards::of(&cards.of_print(print)?.id))
                .map(|def| &def.effect)
                .collect()
        });
        let blank = effects.as_ref().is_some_and(|effects| effects.is_empty());
        let fills_deck = effects.as_ref().is_none_or(|effects| {
            effects.iter().any(|effect| match effect {
                CardEffect::Item(script) | CardEffect::Supporter(script) => fills_deck(script),
                CardEffect::Pokemon(pokemon) => {
                    pokemon.ability.as_ref().is_some_and(|a| fills_deck(&a.script))
                }
            })
        });
        let leaves_play = effects.as_ref().is_none_or(|effects| {
            effects.iter().any(|effect| match effect {
                CardEffect::Item(script) | CardEffect::Supporter(script) => takes_from_play(script),
                CardEffect::Pokemon(pokemon) => pokemon
                    .ability
                    .as_ref()
                    .is_some_and(|a| takes_from_play(&a.script)),
            })
        });
        let read_in_play = decklist
            .as_ref()
            .map_or_else(Vec::new, |list| names_read_in_play(cards, list));
        let attach_most = decklist
            .as_ref()
            .map_or(u32::MAX, |list| attach_most(cards, list));
        Reacher {
            ranks: RefCell::new(HashMap::new()),
            attach_most,
            cards,
            player,
            decklist,
            shufflers,
            returns,
            blank,
            fills_deck,
            leaves_play,
            read_in_play,
        }
    }

    /// Whether the decklist is known and no card in it has a card file.
    pub(super) fn blank_deck(&self) -> bool {
        self.blank
    }

    /// Whether a card in the decklist may put cards into the deck.
    pub(super) fn fills_deck(&self) -> bool {
        self.fills_deck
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
            // With no card file in the deck, a Benched Pokémon can't do anything a Pokémon
            // left in the hand couldn't.
            Command::PlaceStart { ref bench, .. } => return self.blank && !bench.is_empty(),
            Command::Retreat { .. }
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
            Command::PlayBasic { .. } | Command::Evolve { .. } if self.read_in_play.contains(&data.name) => {
                false
            }
            // A Pokémon on the Bench may be promoted when one leaves play (Run Away Draw takes
            // the last other one), where one in the hand loses the game.
            Command::PlayBasic { .. } if self.leaves_play => false,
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
        // The opponent's cards never count for the player's hand. Nor do the player's cards
        // that stay where they are for the turn: known prizes, the Lost Zone, and the discard
        // pile and the cards in play when nothing can take them back.
        let mut gone = count(&me.prizes) + count(&me.lost_zone);
        if !self.returns.discard {
            gone += count(&me.discard);
        }
        if !self.returns.play {
            for pk in me.active.iter().chain(&me.bench) {
                gone += count(&pk.stack) + count(&pk.attached);
            }
        }
        if copies.saturating_sub(gone) < at_least {
            return false;
        }
        self.can_bring(group, state)
    }

    /// Whether a card the player can still use may bring a card of the group to the hand.
    pub(super) fn can_bring(&self, group: &CardGroup, state: &State) -> bool {
        let me = &state.players[self.player as usize];
        let supporter_used = supporter_played_this_turn(state, self.cards, self.player);
        let group_cards: Vec<&Card> = self
            .decklist
            .iter()
            .flatten()
            .filter_map(|(print, _)| self.cards.of_print(print).filter(|c| names(group, print, c)))
            .collect();
        // The decklist's cards that, searched into the hand, may bring cards in turn: a
        // Pokémon with an Ability (benched from the hand, it may use it: Meowth ex's Last-Ditch
        // Catch), an Item, or a Supporter while none is played, whose effects draw or search
        // (Meowth ex finding Lillie's Determination).
        let able: Vec<&Card> = self
            .decklist
            .iter()
            .flatten()
            .filter_map(|(print, _)| self.cards.of_print(print))
            .filter(|c| {
                cards::of(&c.id).is_some_and(|def| match &def.effect {
                    CardEffect::Pokemon(pokemon) => pokemon.ability.is_some(),
                    CardEffect::Item(script) => moves_cards(script),
                    CardEffect::Supporter(script) => !supporter_used && moves_cards(script),
                })
            })
            .collect();
        let brings = |script: &Script| {
            let mut reach = Reach::default();
            let found = script
                .costs
                .iter()
                .chain(&script.steps)
                .any(|effect| effect_brings(effect, &group_cards, &able, &mut reach));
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

    /// A hint: how promising a command is (higher first). Using a card whose effects can
    /// search the goal's cards into the hand comes first, then one whose effects may bring a
    /// card to the hand (a draw), then other cards, then attaching and retreating.
    pub(super) fn hint(&self, goal: &Goal, state: &State, command: &Command) -> u8 {
        let card_of = |id: Id| self.card(state, id);
        let script_brings = |card: &'a Card| {
            let rank = *self
                .ranks
                .borrow_mut()
                .entry(card.id.as_str())
                .or_insert_with(|| self.script_rank(goal, card));
            (rank > 0).then_some(rank)
        };
        match command {
            Command::PlayCard { card } | Command::PlayBasic { card } | Command::Evolve { card, .. } => {
                match card_of(*card) {
                    Some(c) => script_brings(c).unwrap_or(if c.kind == Kind::Pokemon { 2 } else { 1 }),
                    None => 1,
                }
            }
            Command::UseAbility { pokemon } => {
                let top = state.players[self.player as usize]
                    .active
                    .iter()
                    .chain(&state.players[self.player as usize].bench)
                    .find(|pk| pk.stack.contains(pokemon))
                    .and_then(|pk| pk.stack.last().copied());
                top.and_then(card_of).and_then(script_brings).unwrap_or(1)
            }
            Command::AttachEnergy { .. } | Command::Retreat { .. } => 0,
            Command::PlaceStart { .. } | Command::Attack { .. } | Command::EndTurn => 0,
        }
    }
}

impl<'a> Reacher<'a> {
    /// A card's rank for hints by its card file: 4 when its effects can search a card the goal
    /// names into the hand, 3 when they may bring any card (a draw), else 0.
    fn script_rank(&self, goal: &Goal, card: &Card) -> u8 {
        let named: Vec<&Card> = self.decklist.as_ref().map_or_else(Vec::new, |list| {
            list.iter()
                .filter_map(|(print, _)| Some((print, self.cards.of_print(print)?)))
                .filter(|(print, card)| goal.may_tell_apart(print, card))
                .map(|(_, card)| card)
                .collect()
        });
        let rank = |script: &Script| {
            let mut reach = Reach::default();
            let finds = script
                .costs
                .iter()
                .chain(&script.steps)
                .any(|effect| effect_brings(effect, &named, &[], &mut reach));
            match (finds, reach.any) {
                (true, _) => 4,
                (false, true) => 3,
                (false, false) => 0,
            }
        };
        match cards::of(&card.id).map(|def| &def.effect) {
            Some(CardEffect::Item(script) | CardEffect::Supporter(script)) => rank(script),
            Some(CardEffect::Pokemon(pokemon)) => pokemon.ability.as_ref().map_or(0, |a| rank(&a.script)),
            None => 0,
        }
    }
}

/// Whether the goal reads nothing but the player's hand (a part that doesn't say: no).
pub(super) fn reads_only_the_hand(goal: &Goal) -> bool {
    #[allow(unreachable_patterns)]
    match goal {
        Goal::InHand { .. } => true,
        Goal::And { parts } | Goal::Or { parts } => parts.iter().all(reads_only_the_hand),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => false,
        _ => false,
    }
}

/// Whether the script shuffles the hand into the deck.
pub(super) fn shuffles_hand(script: &Script) -> bool {
    script.costs.iter().chain(&script.steps).any(shuffles_hand_effect)
}

/// Whether the effect shuffles the hand into the deck, or reads the hand's size (which tells
/// a hand with one more card apart the same way).
pub(super) fn shuffles_hand_effect(e: &Effect) -> bool {
    match e {
        Effect::ShuffleHandIntoDeck { .. } => true,
        Effect::When { then, .. } => shuffles_hand_effect(then),
        Effect::FlipCoin { heads } => heads.as_deref().is_some_and(shuffles_hand_effect),
        // Reads the hand's size: keeping a card changes what it draws, as a shuffle-in does.
        Effect::DrawUntil { .. } => true,
        // Your own hand to the bottom of your deck works as a shuffle-in.
        Effect::HandToDeckBottom { whose } => *whose == Whose::Yours,
        Effect::DrawFor { .. }
        | Effect::Attach { .. }
        | Effect::Devolve { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Discard { .. }
        | Effect::Search { .. }
        | Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::EvolveSkippingStage1
        | Effect::Draw { .. }
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Unclassified
        | Effect::SpecialCondition { .. } => false,
    }
}

/// The most Energy the decklist's card files can attach in a turn (`docs/solver.md`, "The
/// Energy cap"): for each card whose effects attach Energy, the most they attach times its
/// copies (over-counting is fine); `u32::MAX` when an effect has no most.
fn attach_most(cards: &Cards, list: &Contents) -> u32 {
    fn most(e: &Effect) -> u32 {
        match e {
            Effect::Search {
                to: Zone::Attached { .. },
                count,
                ..
            } => count.max,
            Effect::Attach { .. } => 1,
            Effect::When { then, .. } => most(then),
            Effect::FlipCoin { heads } => heads.as_deref().map_or(0, most),
            Effect::DrawFor { .. }
            | Effect::Devolve { .. }
            | Effect::HandToDeckBottom { .. }
            | Effect::OpponentDraws { .. }
            | Effect::Search { .. }
            | Effect::Discard { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::DrawUntil { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => 0,
        }
    }
    let mut total = 0u32;
    for (print, n) in list {
        let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
            continue;
        };
        for script in scripts_of(&def.effect) {
            for e in script.costs.iter().chain(&script.steps) {
                total = total.saturating_add(most(e).saturating_mul(*n));
            }
        }
    }
    total
}

/// Whether the script puts cards into the deck: shuffling the hand or a Pokémon in.
fn fills_deck(script: &Script) -> bool {
    fn effect(e: &Effect) -> bool {
        match e {
            Effect::ShuffleHandIntoDeck { .. }
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::Search { to: Zone::Deck, .. } => true,
            Effect::HandToDeckBottom { whose } => *whose == Whose::Yours,
            Effect::When { then, .. } => effect(then),
            Effect::FlipCoin { heads } => heads.as_deref().is_some_and(effect),
            Effect::DrawFor { .. }
            | Effect::Attach { .. }
            | Effect::Devolve { .. }
            | Effect::OpponentDraws { .. }
            | Effect::Discard { .. }
            | Effect::Search { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::DrawUntil { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => false,
        }
    }
    script.costs.iter().chain(&script.steps).any(effect)
}

/// Whether the script may take a Pokémon out of play.
pub(super) fn takes_from_play(script: &Script) -> bool {
    fn effect(e: &Effect) -> bool {
        match e {
            Effect::ShuffleThisPokemonIntoDeck => true,
            Effect::When { then, .. } => effect(then),
            Effect::FlipCoin { heads } => heads.as_deref().is_some_and(effect),
            // Devolving keeps the Pokémon in play.
            Effect::DrawFor { .. }
            | Effect::Attach { .. }
            | Effect::Devolve { .. }
            | Effect::HandToDeckBottom { .. }
            | Effect::OpponentDraws { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::Discard { .. }
            | Effect::Search { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::EvolveSkippingStage1
            | Effect::Draw { .. }
            | Effect::DrawUntil { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => false,
        }
    }
    script.costs.iter().chain(&script.steps).any(effect)
}

/// Whether the script's effects may put cards into the hand or into play: a draw or a search.
fn moves_cards(script: &Script) -> bool {
    fn effect(e: &Effect) -> bool {
        match e {
            Effect::Draw { .. }
            | Effect::DrawUntil { .. }
            | Effect::Search { .. }
            | Effect::DrawFor { .. }
            | Effect::Attach { .. }
            | Effect::Devolve { .. } => true,
            Effect::When { then, .. } => effect(then),
            Effect::FlipCoin { heads } => heads.as_deref().is_some_and(effect),
            Effect::HandToDeckBottom { .. }
            | Effect::OpponentDraws { .. }
            | Effect::Discard { .. }
            | Effect::ShuffleDeck
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::ShuffleThisPokemonIntoDeck
            | Effect::MoreDamageThisTurn { .. }
            | Effect::Unclassified
            | Effect::SpecialCondition { .. } => false,
        }
    }
    script.costs.iter().chain(&script.steps).any(effect)
}

/// Whether the effect can put one of `group` (their cards) into the hand; draws, bringing
/// Pokémon into play from the deck, and searching the hand for one of `able` (Pokémon with an
/// Ability) set `reach.any` (they may bring anything).
fn effect_brings(effect: &Effect, group: &[&Card], able: &[&Card], reach: &mut Reach) -> bool {
    match effect {
        Effect::Draw { .. } => {
            reach.any = true;
            false
        }
        Effect::Search { filter, to, .. } => match to {
            Zone::Hand => {
                if able.iter().any(|card| filter.passes(card)) {
                    reach.any = true;
                }
                group.iter().any(|card| filter.passes(card))
            }
            // Into play (the Bench): a Pokémon there may have an Ability that does.
            _ => {
                reach.any = true;
                false
            }
        },
        Effect::When { then, .. } => effect_brings(then, group, able, reach),
        Effect::FlipCoin { heads } => heads
            .as_ref()
            .is_some_and(|e| effect_brings(e, group, able, reach)),
        Effect::DrawUntil { .. } | Effect::DrawFor { .. } => {
            reach.any = true;
            false
        }
        // The Evolution cards of a Pokémon in play back to the hand.
        Effect::Devolve { .. } => group
            .iter()
            .any(|card| cards::dsl::evolution_pokemon().passes(card)),
        Effect::Attach { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Discard { .. }
        | Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::EvolveSkippingStage1
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Unclassified
        | Effect::SpecialCondition { .. } => false,
    }
}
