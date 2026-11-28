//! Card effects as engine steps (`docs/engine.md`, "Effect kinds", one-shot): what the
//! card files' DSL (`crate::cards::dsl`) builds, and how each step runs.
//!
//! Playing an Item: `playCard`, the card moves to pending, its script's costs and steps run
//! (pausing at choices), then it moves to the discard pile and the action ends.

use crate::card_data::{Card, Kind};
use crate::cards::{self, CardEffect, Script};
use crate::game::action::{ActionKind, ChangeKind, NewCard, Seen, Zone};
use crate::game::{Id, Player};

use super::setup::at;
use super::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Reason, Session, Step};

/// One step of a card's effect: plain data.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// The player discards `count` cards of their choice from `from` (only the hand so far).
    Discard {
        from: Zone,
        count: u32,
    },
    /// The player looks through `from` (only the deck so far) for cards that pass `filter`
    /// and puts the ones they choose into `to` (only the hand so far).
    Search {
        from: Zone,
        filter: Filter,
        count: Count,
        to: Zone,
        /// Both players see the cards found.
        reveal: bool,
    },
    ShuffleDeck,
}

/// What a card must be: every property holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub all: Vec<Property>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Pokemon,
    /// No Rule Box (Pokémon ex, Mega Evolution Pokémon ex).
    NoRuleBox,
}

/// How many cards a step takes: between `min` and `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    pub min: u32,
    pub max: u32,
}

impl Filter {
    pub fn passes(&self, card: &Card) -> bool {
        self.all.iter().all(|p| match p {
            Property::Pokemon => card.kind == Kind::Pokemon,
            Property::NoRuleBox => card.rule_box().is_none(),
        })
    }
}

/// The script of a card from the hand, if it has a card file.
fn script(s: &Session, card: Id) -> Option<&'static Script> {
    let data = s.card(card)?;
    match &cards::of(&data.id)?.effect {
        CardEffect::Item(script) => Some(script),
    }
}

/// Whether the player can play this Item now. Reads only what the player can see.
pub(super) fn check_play(s: &Session, player: Player, card: Id) -> Result<(), Reason> {
    let me = &s.state.players[player as usize];
    if !me.hand.contains(&card) {
        return Err(Reason::NotInHand);
    }
    if !s.card(card).is_some_and(|c| c.kind == Kind::Trainer) {
        return Err(Reason::NotATrainer);
    }
    let script = script(s, card).ok_or(Reason::CardUnsupported)?;
    for cost in &script.costs {
        if !can_pay(s, player, card, cost) {
            return Err(Reason::ConditionNotMet);
        }
    }
    Ok(())
}

fn can_pay(s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
    match cost {
        Effect::Discard {
            from: Zone::Hand,
            count,
        } => {
            let others = s.state.players[player as usize]
                .hand
                .iter()
                .filter(|&&id| id != card)
                .count();
            others as u32 >= *count
        }
        _ => false,
    }
}

/// The steps of a checked `PlayCard`.
pub(super) fn play_steps(s: &Session, player: Player, card: Id) -> Vec<Step> {
    let script = script(s, card).expect("checked");
    let mut steps = vec![Step::PlayItem { player, card }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::ItemDone { player, card });
    steps
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::PlayItem { player, card } => {
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Pending),
            })?;
            Ok(None)
        }
        Step::ItemDone { card, .. } => {
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Discard),
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::Effect { player, ref effect } => match effect.clone() {
            Effect::Discard {
                from: Zone::Hand,
                count,
            } => {
                let hand = s.state.players[player as usize].hand.clone();
                if hand.len() as u32 == count {
                    discard(s, hand)?;
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Discard,
                    options: hand.into_iter().map(Pick::Card).collect(),
                    min: count,
                    max: count,
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Search {
                from: Zone::Deck,
                filter,
                count,
                ..
            } => {
                let Some(pool) = s.state.players[player as usize].deck.contents.clone() else {
                    return Err(EngineError::Unsupported(
                        "a search of a deck the session doesn't know",
                    ));
                };
                s.change(ChangeKind::LookAtDeck {
                    player,
                    contents: Some(pool.clone()),
                })?;
                let found: Vec<Pick> = pool
                    .iter()
                    .filter(|(print, _)| s.cards.of_print(print).is_some_and(|c| filter.passes(c)))
                    .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.clone()), *n as usize))
                    .collect();
                if found.is_empty() {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Search,
                    min: count.min.min(found.len() as u32),
                    max: count.max.min(found.len() as u32),
                    options: found,
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ShuffleDeck => {
                s.change(ChangeKind::Shuffle { player })?;
                Ok(None)
            }
            effect => Err(EngineError::Unsupported(unsupported(&effect))),
        },
        step => unreachable!("{step:?} isn't an effect step"),
    }
}

fn unsupported(effect: &Effect) -> &'static str {
    match effect {
        Effect::Discard { .. } => "a discard from anywhere but the hand",
        Effect::Search { .. } => "a search of anything but the deck",
        Effect::ShuffleDeck => "shuffling the deck",
    }
}

/// A paused effect step, given the player's choice.
pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    let (Step::Effect { player, effect }, Input::Picks(picks)) = (step, input) else {
        unreachable!("an effect step waits for a choice");
    };
    match effect {
        Effect::Discard { .. } => {
            let cards = picks.into_iter().map(card_pick).collect();
            discard(s, cards)
        }
        Effect::Search { to, reveal, .. } => {
            if picks.is_empty() {
                return Ok(());
            }
            let cards = picks
                .into_iter()
                .map(|p| match p {
                    Pick::Print(print) => NewCard {
                        id: s.new_id(),
                        card: Some(print),
                    },
                    p => unreachable!("{p:?} isn't a card in the deck"),
                })
                .collect();
            s.change(ChangeKind::FromDeck {
                player,
                cards,
                to: at(to),
                seen: reveal.then_some(Seen::All),
            })
        }
        Effect::ShuffleDeck => unreachable!("a shuffle has no choice"),
    }
}

fn card_pick(pick: Pick) -> Id {
    match pick {
        Pick::Card(id) => id,
        p => unreachable!("{p:?} isn't a card"),
    }
}

fn discard(s: &mut Session, cards: Vec<Id>) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Discard),
    })
}
