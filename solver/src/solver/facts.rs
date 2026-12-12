//! What the solver reads of each kind of effect, condition and trigger, in one place (ticket
//! cards 01). The speed-ups and line rules ask these facts instead of matching on the kinds,
//! so a new `Effect` variant needs one arm here (plus its run in `engine/effect.rs`).
//!
//! A kind with no facts of its own (`Effect::Unclassified`, the test-only stand-in) gets
//! `EffectFacts::UNKNOWN`: the conservative answer to each fact. It is never harmless, makes
//! no card inert, isn't classified by the line rules, and may shuffle, draw, fill the deck or
//! take cards back from anywhere.
//!
//! Facts that depend on a card (does this search find it?) carry filters and zones, not
//! answers. `When` and `FlipCoin` carry their inner effect and `Modes` each mode's steps
//! (`Effect::inner`), and `Effect::walk` yields the facts of an effect and of every effect
//! inside it, so readers never recurse themselves: each mode reads as its own effects.
//!
//! Readers that match a whole script's shape keep their own match, as the facts can't say it:
//! - `thin::shuffle_then_draw`: a Supporter that is exactly "shuffle your hand into your deck,
//!   then draw n" (its count and condition).
//! - `rules::plain_draw`: an Energy's attach trigger whose every step is a plain draw.
//! - `sure_outs::sure_search`: an Item that is exactly "discard n, search your deck for up to
//!   1 card, then shuffle".

use std::sync::LazyLock;

use crate::cards::{self, Script};
use crate::engine::{Condition, Count, Effect, Filter, Trigger, Whose};
use crate::game::action::Zone;

/// Every card passes: what an unknown kind may read or take.
pub(crate) static ANY: Filter = Filter {
    all: Vec::new(),
    or: None,
};

/// Evolution Pokémon cards: what a devolve puts back into the hand.
static EVOLUTIONS: LazyLock<Filter> = LazyLock::new(cards::dsl::evolution_pokemon);

/// A discard: the player picks cards that pass `filter` from `from`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DiscardFact<'a> {
    pub(crate) from: Zone,
    pub(crate) count: Count,
    pub(crate) filter: &'a Filter,
}

/// A search: the player picks cards that pass `filter` from `from` and puts them into `to`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SearchFact<'a> {
    pub(crate) from: Zone,
    pub(crate) to: Zone,
    pub(crate) filter: &'a Filter,
}

/// A place a card can be, for what an effect moves (the map of ways, ADR 0010).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Spot {
    Hand,
    Discard,
    /// The player's deck, as they know it (with their unknown prizes before their first look
    /// at it).
    Deck,
    /// The player's Active Spot: a Pokémon by its top card.
    Active,
    /// The player's Bench: a Pokémon by its top card.
    Bench,
    /// Attached to the player's Active.
    OnActive,
    /// Attached to one of the player's Benched Pokémon.
    OnBench,
    /// The Stadium in play.
    Stadium,
}

/// The place a zone an effect names is, for what it moves; none for a zone the map has no
/// place for.
fn zone_spot(zone: Zone) -> Option<Spot> {
    match zone {
        Zone::Hand => Some(Spot::Hand),
        Zone::Deck => Some(Spot::Deck),
        Zone::Discard => Some(Spot::Discard),
        Zone::Bench => Some(Spot::Bench),
        Zone::Active => Some(Spot::Active),
        _ => None,
    }
}

/// What an effect moves (ADR 0010, "a way holds what it moves"): the player's own cards that
/// pass `cards` (a Pokémon by its top card), from one place to another. `drawn`: the cards
/// are whichever come off the deck (a draw), not chosen. `this`: the card moved is the Pokémon
/// whose Ability it is, with its attached cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MoveFact<'a> {
    pub(crate) cards: &'a Filter,
    pub(crate) from: Spot,
    pub(crate) to: Spot,
    pub(crate) drawn: bool,
    pub(crate) this: bool,
}

impl<'a> MoveFact<'a> {
    fn new(cards: &'a Filter, from: Spot, to: Spot) -> MoveFact<'a> {
        MoveFact {
            cards,
            from,
            to,
            drawn: false,
            this: false,
        }
    }
}

/// What the solver reads of one effect, not counting the effects inside it (`Effect::inner`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EffectFacts<'a> {
    /// The facts below are the kind's own; `false`: the conservative answers of an unknown kind.
    pub(crate) known: bool,
    /// A line rule reads this kind (`docs/solver.md`, "Outs", Not considered): a card with an
    /// effect no rule classifies is never played by the rules.
    pub(crate) classified: bool,
    /// Harmless for a goal in the hand (owner, 2026-12-03): it can't move a card between zones
    /// (effects on damage, switching an Active, Special Conditions and a deck shuffle alone).
    pub(crate) harmless: bool,
    /// A condition the effect reads (`When`'s, or a draw's count instead).
    pub(crate) condition: Option<Condition>,
    pub(crate) discard: Option<DiscardFact<'a>>,
    pub(crate) search: Option<SearchFact<'a>>,
    /// The filter of the cards an attach picks.
    pub(crate) attach: Option<&'a Filter>,
    /// A filter it reads the player's Pokémon in play by (an attach's target, a devolve's).
    pub(crate) reads_in_play: Option<&'a Filter>,
    /// It takes cards that pass this filter from the discard pile.
    pub(crate) from_discard: Option<&'a Filter>,
    /// It takes cards in play back to the hand or the deck.
    pub(crate) returns_from_play: bool,
    /// It takes a Pokémon out of play (devolving keeps it in play).
    pub(crate) takes_from_play: bool,
    /// It puts cards in play that pass this filter back into the hand (a devolve).
    pub(crate) to_hand_from_play: Option<&'a Filter>,
    /// It puts a Pokémon into play other than into the hand, evolves one from the hand, or
    /// devolves one.
    pub(crate) changes_pokemon_in_play: bool,
    /// It shuffles the player's hand into the deck, or reads the hand's size (which tells a
    /// hand with one more card apart the same way); the hand to the deck's bottom counts.
    pub(crate) shuffles_hand: bool,
    /// It changes the opponent's hand.
    pub(crate) touches_opponents_hand: bool,
    /// It reads the hand's or the deck's size.
    pub(crate) reads_sizes: bool,
    /// It puts cards into the deck.
    pub(crate) fills_deck: bool,
    /// It may put cards into the hand or into play: a draw, a search, an attach, a devolve.
    pub(crate) moves_cards: bool,
    /// It draws cards (any card may come).
    pub(crate) draws: bool,
    /// The most cards it draws (`u32::MAX`: no most, such as "draw until").
    pub(crate) draws_most: u32,
    /// The most Energy it attaches (`u32::MAX`: no most).
    pub(crate) attaches: u32,
    /// It switches the player's own Active with one of their Benched Pokémon (Switch, Kieran's
    /// first mode): a way to the Can attack goal's Active piece.
    pub(crate) switches_your_active: bool,
    /// It evolves a Basic straight to a Stage 2 from the hand (Rare Candy): a way to the In
    /// play piece.
    pub(crate) evolves_skipping_stage_1: bool,
    /// It discards Pokémon Tools in play (Tool Scrapper): a way to turn off what a Tool turns
    /// on (Genesect's ACE Nullifier), ticket M6b 11. Its other facts stay the unknown kind's.
    pub(crate) discards_tools: bool,
}

impl EffectFacts<'static> {
    /// An effect that does nothing the solver reads.
    const QUIET: EffectFacts<'static> = EffectFacts {
        known: true,
        classified: true,
        harmless: true,
        condition: None,
        discard: None,
        search: None,
        attach: None,
        reads_in_play: None,
        from_discard: None,
        returns_from_play: false,
        takes_from_play: false,
        to_hand_from_play: None,
        changes_pokemon_in_play: false,
        shuffles_hand: false,
        touches_opponents_hand: false,
        reads_sizes: false,
        fills_deck: false,
        moves_cards: false,
        draws: false,
        draws_most: 0,
        attaches: 0,
        switches_your_active: false,
        evolves_skipping_stage_1: false,
        discards_tools: false,
    };

    /// A kind no reader knows: the conservative answer to each fact.
    pub(crate) const UNKNOWN: EffectFacts<'static> = EffectFacts {
        known: false,
        classified: false,
        harmless: false,
        condition: None,
        discard: None,
        search: None,
        attach: None,
        reads_in_play: Some(&ANY),
        from_discard: Some(&ANY),
        returns_from_play: true,
        takes_from_play: true,
        to_hand_from_play: Some(&ANY),
        changes_pokemon_in_play: true,
        shuffles_hand: true,
        touches_opponents_hand: true,
        reads_sizes: true,
        fills_deck: true,
        moves_cards: true,
        draws: true,
        draws_most: u32::MAX,
        attaches: u32::MAX,
        switches_your_active: false,
        evolves_skipping_stage_1: false,
        discards_tools: false,
    };
}

impl Effect {
    /// The facts the solver reads of this effect (not of the one inside it: see `walk`).
    pub(crate) fn facts(&self) -> EffectFacts<'_> {
        let q = EffectFacts::QUIET;
        match self {
            Effect::Discard { from, count, filter } => EffectFacts {
                harmless: false,
                discard: Some(DiscardFact {
                    from: *from,
                    count: *count,
                    filter,
                }),
                ..q
            },
            Effect::Search {
                from,
                filter,
                count,
                to,
                ..
            } => EffectFacts {
                harmless: false,
                // Back into the deck (Sacred Ash): no rule reads it yet.
                classified: *to != Zone::Deck,
                search: Some(SearchFact {
                    from: *from,
                    to: *to,
                    filter,
                }),
                from_discard: match from {
                    Zone::Deck => None,
                    Zone::Discard => Some(filter),
                    _ => Some(&ANY),
                },
                returns_from_play: !matches!(from, Zone::Deck | Zone::Discard),
                changes_pokemon_in_play: *to != Zone::Hand,
                fills_deck: *to == Zone::Deck,
                moves_cards: true,
                attaches: if matches!(to, Zone::Attached { .. }) {
                    count.max
                } else {
                    0
                },
                ..q
            },
            // A switch limited to some Benched Pokémon, or to an Active of a kind, isn't a way
            // to any wanted Active.
            Effect::SwitchActive {
                whose,
                filter,
                active,
            } => EffectFacts {
                switches_your_active: *whose == Whose::Yours && filter.is_any() && active.is_any(),
                ..q
            },
            Effect::ShuffleDeck
            | Effect::SpecialCondition { .. }
            | Effect::MoreDamageThisTurn { .. }
            | Effect::ThisTurn(_)
            | Effect::Modes(_)
            | Effect::Lockout(_)
            | Effect::SelfDamage { .. }
            | Effect::AttackDamage { .. } => q,
            // Its Knock Out may take Prize cards; a count of the hand reads its size.
            Effect::Counters { count, .. } => EffectFacts {
                classified: false,
                harmless: false,
                moves_cards: true,
                reads_sizes: matches!(count, Some(crate::engine::DamageCount::CardsInHand(_))),
                ..q
            },
            Effect::ShuffleHandIntoDeck { each_player } => EffectFacts {
                harmless: false,
                shuffles_hand: true,
                touches_opponents_hand: *each_player,
                fills_deck: true,
                ..q
            },
            Effect::EvolveSkippingStage1 => EffectFacts {
                harmless: false,
                changes_pokemon_in_play: true,
                evolves_skipping_stage_1: true,
                ..q
            },
            Effect::Draw {
                count,
                instead,
                each_player,
            } => EffectFacts {
                harmless: false,
                condition: instead.map(|(c, _)| c),
                touches_opponents_hand: *each_player,
                moves_cards: true,
                draws: true,
                draws_most: instead.map_or(*count, |(_, n)| n.max(*count)),
                ..q
            },
            Effect::When { condition, .. } => EffectFacts {
                condition: Some(*condition),
                ..q
            },
            Effect::FlipCoin { .. } => q,
            Effect::ShuffleThisPokemonIntoDeck => EffectFacts {
                harmless: false,
                returns_from_play: true,
                takes_from_play: true,
                fills_deck: true,
                ..q
            },
            Effect::DrawUntil { .. } => EffectFacts {
                harmless: false,
                // Reads the hand's size: keeping a card changes what it draws.
                shuffles_hand: true,
                reads_sizes: true,
                moves_cards: true,
                draws: true,
                draws_most: u32::MAX,
                ..q
            },
            Effect::DrawFor { .. } => EffectFacts {
                harmless: false,
                classified: false,
                moves_cards: true,
                draws: true,
                draws_most: u32::MAX,
                ..q
            },
            Effect::Attach {
                from, filter, onto, ..
            } => EffectFacts {
                harmless: false,
                classified: false,
                attach: Some(filter),
                reads_in_play: Some(onto),
                from_discard: Some(if *from == Zone::Discard { filter } else { &ANY }),
                returns_from_play: *from != Zone::Discard,
                moves_cards: true,
                attaches: 1,
                ..q
            },
            // A move between the player's Pokémon: no line rule reads it yet. It can add one
            // Energy to a Pokémon (the Energy cap), and reads every Pokémon in play.
            Effect::MoveAttached { .. } => EffectFacts {
                harmless: false,
                classified: false,
                reads_in_play: Some(&ANY),
                moves_cards: true,
                attaches: 1,
                ..q
            },
            Effect::Devolve { filter } => EffectFacts {
                harmless: false,
                classified: false,
                reads_in_play: Some(filter),
                returns_from_play: true,
                to_hand_from_play: Some(&EVOLUTIONS),
                changes_pokemon_in_play: true,
                moves_cards: true,
                ..q
            },
            Effect::HandToDeckBottom { whose } => EffectFacts {
                harmless: false,
                classified: false,
                // Your own hand to the bottom of your deck works as a shuffle-in.
                shuffles_hand: *whose == Whose::Yours,
                touches_opponents_hand: *whose == Whose::Opponents,
                fills_deck: *whose == Whose::Yours,
                ..q
            },
            Effect::OpponentDraws { .. } => EffectFacts {
                harmless: false,
                classified: false,
                touches_opponents_hand: true,
                ..q
            },
            // Discards Tools from both players' Pokémon in play: no line rule reads it yet.
            Effect::DiscardTools { .. } => EffectFacts {
                discards_tools: true,
                ..EffectFacts::UNKNOWN
            },
            Effect::Unclassified => EffectFacts::UNKNOWN,
        }
    }

    /// What this effect moves of the player's own cards, by the effect's text (not the
    /// effects inside it). The map of ways' catalogue reads it; a kind with none listed yet
    /// moves nothing the map reads, and grows here as the map covers more pieces.
    pub(crate) fn moves(&self) -> Vec<MoveFact<'_>> {
        match self {
            // The chosen Benched Pokémon to the Active Spot, the Active to the Bench, each
            // through its filter.
            Effect::SwitchActive {
                whose: Whose::Yours,
                filter,
                active,
            } => vec![
                MoveFact::new(filter, Spot::Bench, Spot::Active),
                MoveFact::new(active, Spot::Active, Spot::Bench),
            ],
            // The chosen attached card from one of your Pokémon to another: as the map reads
            // places, from a Benched Pokémon to the Active and from the Active to the Bench.
            Effect::MoveAttached { filter } => vec![
                MoveFact::new(filter, Spot::OnBench, Spot::OnActive),
                MoveFact::new(filter, Spot::OnActive, Spot::OnBench),
            ],
            // A search of the deck or a recovery from the discard pile: the chosen cards
            // from where it looks to where it puts them (the hand, the Bench, the deck).
            Effect::Search { from, filter, to, .. } => match (zone_spot(*from), zone_spot(*to)) {
                (Some(from), Some(to)) => vec![MoveFact::new(filter, from, to)],
                _ => Vec::new(),
            },
            // A card from the discard pile attached to a Benched Pokémon.
            Effect::Attach {
                from: Zone::Discard,
                filter,
                to: Zone::Bench,
                ..
            } => vec![MoveFact::new(filter, Spot::Discard, Spot::OnBench)],
            // The chosen cards from the hand to the discard pile (a discard cost).
            Effect::Discard {
                from: Zone::Hand,
                filter,
                ..
            } => vec![MoveFact::new(filter, Spot::Hand, Spot::Discard)],
            // A draw: cards from the deck to the hand, whichever they are.
            Effect::Draw { .. } | Effect::DrawUntil { .. } | Effect::DrawFor { .. } => vec![MoveFact {
                drawn: true,
                ..MoveFact::new(&ANY, Spot::Deck, Spot::Hand)
            }],
            // The Pokémon using the Ability, with its attached cards, from wherever it is in
            // play into the deck.
            Effect::ShuffleThisPokemonIntoDeck => [Spot::Active, Spot::Bench]
                .into_iter()
                .map(|from| MoveFact {
                    this: true,
                    ..MoveFact::new(&ANY, from, Spot::Deck)
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The effects that run inside this one: `When`'s `then`, `FlipCoin`'s `heads`, each
    /// step of each of `Modes`' modes.
    fn inner(&self) -> Vec<&Effect> {
        match self {
            Effect::When { then, .. } => vec![then],
            Effect::FlipCoin { heads } => heads.as_deref().into_iter().collect(),
            Effect::Modes(modes) => modes.iter().flatten().collect(),
            _ => Vec::new(),
        }
    }

    /// The facts of this effect, then of each effect inside it, depth first.
    pub(crate) fn walk(&self) -> impl Iterator<Item = EffectFacts<'_>> {
        let mut out = Vec::new();
        let mut stack = vec![self];
        while let Some(effect) = stack.pop() {
            out.push(effect.facts());
            stack.extend(effect.inner().into_iter().rev());
        }
        out.into_iter()
    }
}

/// The facts of every effect of the script, costs then steps, each walked.
pub(crate) fn of_script(script: &Script) -> impl Iterator<Item = EffectFacts<'_>> {
    script.costs.iter().chain(&script.steps).flat_map(Effect::walk)
}

/// `of_script` of a card's script, each fact with the index of its effect among the costs
/// then steps, worked out once on this thread and kept: a card's script is static, so its
/// address names it, and its facts never change.
pub(crate) fn of_card_script(script: &'static Script) -> std::rc::Rc<[(usize, EffectFacts<'static>)]> {
    type Kept = std::collections::HashMap<usize, std::rc::Rc<[(usize, EffectFacts<'static>)]>>;
    thread_local! {
        static KEPT: std::cell::RefCell<Kept> = std::cell::RefCell::new(Kept::new());
    }
    let at = script as *const Script as usize;
    KEPT.with(|kept| {
        if let Some(facts) = kept.borrow().get(&at) {
            return facts.clone();
        }
        let facts: std::rc::Rc<[_]> = script
            .costs
            .iter()
            .chain(&script.steps)
            .enumerate()
            .flat_map(|(i, effect)| effect.walk().map(move |f| (i, f)))
            .collect();
        kept.borrow_mut().insert(at, facts.clone());
        facts
    })
}

impl Condition {
    /// The name of the player's Pokémon in play the condition reads, if it reads one.
    pub(crate) fn named_in_play(self) -> Option<&'static str> {
        match self {
            Condition::InPlayNamed { name, .. } => Some(name),
            Condition::PrizesRemaining { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::KnockedOutLastTurn
            | Condition::DrewCards
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::StadiumInPlay(_)
            | Condition::Switched => None,
        }
    }

    /// `Some(n)` when the condition holds exactly while the player has `n` Prize cards left.
    pub(crate) fn prizes_exactly(self) -> Option<u32> {
        match self {
            Condition::PrizesRemaining {
                whose: Whose::Yours,
                n,
            } => Some(n),
            Condition::PrizesRemaining {
                whose: Whose::Opponents,
                ..
            }
            | Condition::KnockedOutLastTurn
            | Condition::InPlayNamed { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::DrewCards
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::StadiumInPlay(_)
            | Condition::Switched => None,
        }
    }
}

impl Trigger {
    /// Whether the trigger fires only on the Pokémon being benched from the hand (one that
    /// might fire on a card moving from the hand otherwise breaks the rules that read it).
    pub(crate) fn only_benched_from_hand(self) -> bool {
        match self {
            Trigger::PlayedFromHandToBench => true,
            Trigger::PlayedFromHandToEvolve => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::dsl::*;

    #[test]
    fn a_choose_one_walks_each_modes_steps_as_its_own_effects() {
        // A draw in one mode and a search in the other: both are read, after the modes.
        let modes = choose_one([
            Script::from(draw(2)),
            search(Deck, pokemon(), up_to(1), Hand).then(shuffle_deck()),
        ]);
        let facts: Vec<_> = modes.walk().collect();
        assert_eq!(facts.len(), 4);
        assert!(facts[0].harmless && !facts[0].draws);
        assert!(facts[1].draws);
        assert!(facts[2].search.is_some());
        assert!(!facts.iter().all(|f| f.harmless));
    }
}
