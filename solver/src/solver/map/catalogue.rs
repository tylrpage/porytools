//! The catalogue (ADR 0010, "The catalogue"): what each effect of a decklist's cards needs and
//! moves, read from the card files once per decklist by DSL word (`Effect::moves`), with the
//! actions of the game entered once as effects of the same shape. A card is never left out for
//! its kind: every Trainer's script, every Ability and every attach trigger is read, and an
//! effect whose word moves nothing the map reads yet has no entry. Attacks end the turn, so
//! they are never a way this turn.

use crate::card_data::Cards;
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Effect, Filter};
use crate::game::Print;
use crate::solver::facts::{ANY, Spot};

use super::graph::{At, Group, Piece};

/// An action of the game, entered in the catalogue as an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// The turn's retreat (rulebook): the Active to the Bench, a Benched Pokémon to the Active
    /// Spot, Energy attached to the Active to the discard pile for the Retreat Cost.
    Retreat,
}

/// Where an entry's effect comes from, which says how it is played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Action(Action),
    /// A Trainer's script, played from the hand.
    Trainer(Print),
    /// A Pokémon's Ability, used while it is in play; `triggered` when it fires on its own (on
    /// being benched, on evolving) rather than as a command.
    Ability {
        print: Print,
        triggered: bool,
    },
    /// An Energy's attach trigger, run when it is attached from the hand.
    AttachTrigger(Print),
}

/// One thing an effect moves: the player's own cards passing `cards`, from one place to
/// another.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) cards: Filter,
    pub(crate) from: Spot,
    pub(crate) to: Spot,
}

/// One effect of the catalogue: what plays it, the pieces its own text needs whatever it
/// serves, and what it moves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) source: Source,
    /// The mode picked at each "Choose 1" on the way to the effect, outermost first (Kieran's
    /// switch is mode 0).
    pub(crate) modes: Vec<u32>,
    pub(crate) needs: Vec<Piece>,
    pub(crate) moves: Vec<Moved>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Catalogue {
    pub(crate) entries: Vec<Entry>,
}

impl Catalogue {
    /// The catalogue of a decklist (its prints, once each): the actions of the game first,
    /// then each card's effects in the list's order.
    pub(crate) fn of(cards: &Cards, prints: &[Print]) -> Catalogue {
        let mut entries = vec![retreat()];
        for print in prints {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            let Some(def) = cards::of(&card.id) else {
                continue;
            };
            if let Some(script) = def.effect.script() {
                let needs = vec![Piece::InHand(Group::print(print))];
                read(script, &Source::Trainer(print.clone()), &needs, &mut entries);
            }
            if let CardEffect::Pokemon(pokemon) = &def.effect
                && let Some(ability) = &pokemon.ability
            {
                let source = Source::Ability {
                    print: print.clone(),
                    triggered: ability.trigger.is_some(),
                };
                let needs = vec![Piece::Pokemon {
                    cards: Group::print(print),
                    at: At::InPlay,
                }];
                read(&ability.script, &source, &needs, &mut entries);
            }
            if let Some(script) = cards::attach_script(card) {
                let needs = vec![Piece::InHand(Group::print(print))];
                read(
                    script,
                    &Source::AttachTrigger(print.clone()),
                    &needs,
                    &mut entries,
                );
            }
        }
        Catalogue { entries }
    }
}

/// The retreat's entry, in the same shape as a card's: it needs the retreat not used this turn
/// and the Retreat Cost paid (the rulebook; the engine says what the cost comes to).
fn retreat() -> Entry {
    Entry {
        source: Source::Action(Action::Retreat),
        modes: Vec::new(),
        needs: vec![Piece::RetreatNotUsed, Piece::RetreatCostPaid],
        moves: vec![
            Moved {
                cards: ANY.clone(),
                from: Spot::Bench,
                to: Spot::Active,
            },
            Moved {
                cards: ANY.clone(),
                from: Spot::Active,
                to: Spot::Bench,
            },
            Moved {
                cards: ANY.clone(),
                from: Spot::OnActive,
                to: Spot::Discard,
            },
        ],
    }
}

/// An entry for each effect of the script (costs, then steps, and each mode's steps) that
/// moves something.
fn read(script: &Script, source: &Source, needs: &[Piece], out: &mut Vec<Entry>) {
    for effect in script.costs.iter().chain(&script.steps) {
        walk(effect, source, needs, &mut Vec::new(), out);
    }
}

/// The effect, and inside a "Choose 1" each mode's steps with the mode noted. A `When` or a
/// coin flip isn't walked into yet: its condition or its chance is not a need the map holds.
fn walk(effect: &Effect, source: &Source, needs: &[Piece], modes: &mut Vec<u32>, out: &mut Vec<Entry>) {
    if let Effect::Modes(all) = effect {
        for (i, steps) in all.iter().enumerate() {
            modes.push(i as u32);
            for step in steps {
                walk(step, source, needs, modes, out);
            }
            modes.pop();
        }
        return;
    }
    let moves: Vec<Moved> = effect
        .moves()
        .into_iter()
        .map(|m| Moved {
            cards: m.cards.clone(),
            from: m.from,
            to: m.to,
        })
        .collect();
    if !moves.is_empty() {
        out.push(Entry {
            source: source.clone(),
            modes: modes.clone(),
            needs: needs.to_vec(),
            moves,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::cards;

    const SWITCH: &str = "MEG-130";
    const KIERAN: &str = "PRE-113";

    fn bench_to_active(entry: &Entry) -> bool {
        entry
            .moves
            .iter()
            .any(|m| m.from == Spot::Bench && m.to == Spot::Active && m.cards.is_any())
    }

    #[test]
    fn switch_kierans_switch_mode_and_the_retreat_are_entries_of_one_shape() {
        let catalogue = Catalogue::of(cards(), &[SWITCH.into(), KIERAN.into()]);
        let sources: Vec<(&Source, &[u32])> = catalogue
            .entries
            .iter()
            .map(|e| (&e.source, e.modes.as_slice()))
            .collect();
        // Kieran's damage mode moves nothing: no entry.
        assert_eq!(
            sources,
            [
                (&Source::Action(Action::Retreat), &[][..]),
                (&Source::Trainer(SWITCH.into()), &[][..]),
                (&Source::Trainer(KIERAN.into()), &[0][..]),
            ]
        );
        // Each moves a Benched Pokémon to the Active Spot and the Active to the Bench; the
        // retreat also Energy from the Active to the discard pile.
        for entry in &catalogue.entries {
            assert!(bench_to_active(entry), "{entry:?}");
            assert!(
                entry
                    .moves
                    .iter()
                    .any(|m| m.from == Spot::Active && m.to == Spot::Bench)
            );
        }
        assert_eq!(
            catalogue.entries[0].needs,
            [Piece::RetreatNotUsed, Piece::RetreatCostPaid]
        );
        assert_eq!(catalogue.entries[1].needs, [Piece::InHand(Group::print(SWITCH))]);
    }
}
