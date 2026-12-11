//! The catalogue (ADR 0010, "The catalogue"): what each effect of a decklist's cards needs and
//! moves, read from the card files once per decklist by DSL word (`Effect::moves`, and a
//! continuous effect's `retreat_cost`), with the actions of the game entered once as effects of
//! the same shape. A card is never left out for its kind: every Trainer's script, every
//! Ability, every attach trigger and every continuous effect from an Ability is read, and an
//! effect whose word moves nothing the map reads yet has no entry. Attacks end the turn, so
//! they are never a way this turn.

use crate::card_data::Cards;
use crate::cards::{self, CardEffect, Script};
use crate::engine::continuous::{self, ContinuousKind, CostChange, ModifierKind};
use crate::engine::{Effect, Filter};
use crate::game::Print;
use crate::solver::facts::{ANY, Spot};

use super::graph::{At, Group, Piece};

/// An action of the game (rulebook), entered in the catalogue as an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// The turn's retreat: the Active to the Bench, a Benched Pokémon to the Active Spot,
    /// Energy attached to the Active to the discard pile for the Retreat Cost.
    Retreat,
    /// The turn's Energy attachment: an Energy card from the hand onto one of your Pokémon.
    Attach,
    /// A Basic Pokémon from the hand onto the Bench, while a Bench spot is free.
    Bench,
    /// An Evolution card from the hand onto the Pokémon in play it evolves from.
    Evolve,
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
    /// A continuous effect of a Pokémon's Ability, in force while the Pokémon is in play: no
    /// play of its own.
    Continuous(Print),
}

/// One thing an effect moves: the player's own cards passing `cards`, from one place to
/// another; with `onto`, each goes on top of a Pokémon at `to` that it evolves from (the card's
/// own "Evolves from", in the card data).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) cards: Filter,
    pub(crate) from: Spot,
    pub(crate) to: Spot,
    pub(crate) onto: bool,
}

impl Moved {
    fn new(cards: &Filter, from: Spot, to: Spot) -> Moved {
        Moved {
            cards: cards.clone(),
            from,
            to,
            onto: false,
        }
    }
}

/// One effect of the catalogue: what plays it, the pieces its own text needs whatever it
/// serves, what it moves, and the facts it makes true without moving anything (a lower
/// Retreat Cost).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) source: Source,
    /// The mode picked at each "Choose 1" on the way to the effect, outermost first (Kieran's
    /// switch is mode 0).
    pub(crate) modes: Vec<u32>,
    pub(crate) needs: Vec<Piece>,
    pub(crate) moves: Vec<Moved>,
    pub(crate) makes: Vec<Piece>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Catalogue {
    pub(crate) entries: Vec<Entry>,
}

impl Catalogue {
    /// The catalogue of a decklist (its prints, once each): the actions of the game first,
    /// then each card's effects in the list's order.
    pub(crate) fn of(cards: &Cards, prints: &[Print]) -> Catalogue {
        let mut entries = actions();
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
            let in_play = Piece::Pokemon {
                cards: Group::print(print),
                at: At::InPlay,
            };
            if let CardEffect::Pokemon(pokemon) = &def.effect
                && let Some(ability) = &pokemon.ability
            {
                let source = Source::Ability {
                    print: print.clone(),
                    triggered: ability.trigger.is_some(),
                };
                let mut needs = vec![in_play.clone()];
                if ability.once_per_turn {
                    needs.push(Piece::AbilityNotUsed(print.clone()));
                }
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
            // A Retreat Cost lowered or set ("have no Retreat Cost") by an Ability's continuous
            // effect: a way to the Retreat Cost paid, needing the Pokémon in play. Whether it
            // pays the cost of the Active on this board is the engine's to say. A Tool's or a
            // Stadium's isn't read yet.
            for effect in &def.continuous {
                let lowers = matches!(
                    &effect.kind,
                    ContinuousKind::Modifier(ModifierKind::RetreatCost(
                        CostChange::Less(_) | CostChange::Set(_)
                    ))
                );
                if lowers && effect.source == continuous::Source::Ability {
                    entries.push(Entry {
                        source: Source::Continuous(print.clone()),
                        modes: Vec::new(),
                        needs: vec![in_play.clone()],
                        moves: Vec::new(),
                        makes: vec![Piece::RetreatCostPaid],
                    });
                }
            }
        }
        Catalogue { entries }
    }
}

/// The actions of the game, each in the same shape as a card's effect (the rulebook; the
/// engine says whether each is allowed on the board, and what a cost comes to).
fn actions() -> Vec<Entry> {
    let energy = crate::cards::dsl::energy();
    let basic = crate::cards::dsl::basic_pokemon();
    let entry = |action, needs, moves| Entry {
        source: Source::Action(action),
        modes: Vec::new(),
        needs,
        moves,
        makes: Vec::new(),
    };
    vec![
        entry(
            Action::Retreat,
            vec![Piece::RetreatNotUsed, Piece::RetreatCostPaid],
            vec![
                Moved::new(&ANY, Spot::Bench, Spot::Active),
                Moved::new(&ANY, Spot::Active, Spot::Bench),
                Moved::new(&ANY, Spot::OnActive, Spot::Discard),
            ],
        ),
        entry(
            Action::Attach,
            vec![Piece::AttachmentNotUsed],
            vec![
                Moved::new(&energy, Spot::Hand, Spot::OnActive),
                Moved::new(&energy, Spot::Hand, Spot::OnBench),
            ],
        ),
        entry(
            Action::Bench,
            vec![Piece::BenchSpotFree],
            vec![Moved::new(&basic, Spot::Hand, Spot::Bench)],
        ),
        entry(
            Action::Evolve,
            Vec::new(),
            [Spot::Active, Spot::Bench]
                .into_iter()
                .map(|to| Moved {
                    onto: true,
                    ..Moved::new(&ANY, Spot::Hand, to)
                })
                .collect(),
        ),
    ]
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
        .map(|m| Moved::new(m.cards, m.from, m.to))
        .collect();
    if !moves.is_empty() {
        out.push(Entry {
            source: source.clone(),
            modes: modes.clone(),
            needs: needs.to_vec(),
            moves,
            makes: Vec::new(),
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
                (&Source::Action(Action::Attach), &[][..]),
                (&Source::Action(Action::Bench), &[][..]),
                (&Source::Action(Action::Evolve), &[][..]),
                (&Source::Trainer(SWITCH.into()), &[][..]),
                (&Source::Trainer(KIERAN.into()), &[0][..]),
            ]
        );
        // Each moves a Benched Pokémon to the Active Spot and the Active to the Bench; the
        // retreat also Energy from the Active to the discard pile.
        let switches = catalogue
            .entries
            .iter()
            .filter(|e| !matches!(e.source, Source::Action(a) if a != Action::Retreat));
        for entry in switches {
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
        assert_eq!(catalogue.entries[4].needs, [Piece::InHand(Group::print(SWITCH))]);
    }
}
