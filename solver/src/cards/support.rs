//! Card support against the analyses offered (ADR 0006, `docs/engine.md`, "Status"): each
//! part of a card names what it can affect, `reads` maps that to the goal kinds and horizons
//! that read it, and a part without its effect makes the card unsupported only when an
//! offered goal kind under an offered horizon reads it. Every match here is exhaustive, so a
//! new goal kind, horizon or value kind doesn't compile until its row is filled in.

use crate::card_data::{Card, Kind};
use crate::engine::continuous::Source;
use crate::engine::{ContinuousEffect, ContinuousKind, Effect, ValueKind};
use crate::solver::{GoalKind, Horizon};

use super::{CardEffect, PokemonEffect, attack_script, energy_may_provide, of};

/// The analyses the site offers: the goal kinds and the horizons. Support is computed against
/// this list; adding a goal kind or a horizon here recomputes every card's status.
pub struct Offered {
    pub goals: &'static [GoalKind],
    pub horizons: &'static [Horizon],
}

pub const OFFERED: Offered = Offered {
    goals: &[
        GoalKind::InHand,
        GoalKind::InPlay,
        GoalKind::CanAttack,
        GoalKind::EnergyAttached,
    ],
    horizons: &[
        Horizon::ThisTurn,
        Horizon::NextTurn,
        Horizon::YourTurn1,
        Horizon::YourTurn2,
    ],
};

/// What a part of a card can affect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affects {
    /// A value a continuous effect changes.
    Value(ValueKind),
    /// Anything: a script, or text porytools doesn't model.
    Script(When),
}

/// When a script runs, which decides the horizons that can see what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// During the turn: a Trainer, an Ability, a card's unmodelled text.
    Turn,
    /// An attack's text: the turn ends with it, so only a later turn sees what it did (or a
    /// goal about the attack's damage).
    Attack,
}

/// Whether a goal of this kind, under this horizon, can read what the part affects.
pub fn reads(affects: Affects, goal: GoalKind, horizon: Horizon) -> bool {
    // An attack this turn changes what the player has on a later turn of the horizon.
    let after_an_attack = match horizon {
        Horizon::ThisTurn | Horizon::YourTurn1 => false,
        Horizon::NextTurn | Horizon::YourTurn2 => true,
    };
    let reads_damage = match goal {
        GoalKind::InHand | GoalKind::InPlay | GoalKind::CanAttack | GoalKind::EnergyAttached => false,
        #[cfg(test)]
        GoalKind::Damage => true,
    };
    match affects {
        Affects::Script(When::Turn) => true,
        Affects::Script(When::Attack) => after_an_attack || reads_damage,
        Affects::Value(value) => match value {
            // Retreating changes the Active Pokémon, discards Energy and lets a Benched
            // Pokémon's text be used: every goal can see it.
            ValueKind::RetreatCost => true,
            // Whether an attack can be used; after it, its text changes a later turn.
            ValueKind::AttackCost => goal == GoalKind::CanAttack || after_an_attack || reads_damage,
            // A second attack's text and damage, like the first's, show only on a later turn
            // or in a goal that reads damage.
            ValueKind::SecondAttack => after_an_attack || reads_damage,
            // The damage order's values: the passive opponent never attacks, and the offered
            // analyses don't read Knock Outs, so only a goal that reads damage sees them.
            ValueKind::DamageDone
            | ValueKind::DamageTaken
            | ValueKind::Prevent
            | ValueKind::Hp
            | ValueKind::Weakness
            | ValueKind::Resistance
            | ValueKind::PrizeCards => reads_damage,
        },
    }
}

impl Offered {
    /// Whether some offered goal kind, under some offered horizon, reads what the part affects.
    pub fn reads(&self, affects: Affects) -> bool {
        self.goals
            .iter()
            .any(|&g| self.horizons.iter().any(|&h| reads(affects, g, h)))
    }
}

/// A part of a card: its name (a Pokémon's Ability or attack; none for a whole Trainer or
/// Energy), what it can affect, and whether porytools applies its effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part<'c> {
    pub name: Option<&'c str>,
    pub affects: Affects,
    pub applied: bool,
}

/// Every part of the card: a Pokémon's Ability and attacks, a Trainer's or Energy's own
/// effect, then each continuous effect its card file declares, then each "During this turn"
/// effect in its scripts (`during_this_turn`): applied as its kind is when a played card's
/// script always runs it (`continuous::this_turn`), never under a condition, a coin flip, a
/// mode, or in a Pokémon's script.
pub fn parts(card: &Card) -> Vec<Part<'_>> {
    let file = of(&card.id);
    let mut out = Vec::new();
    match card.kind {
        Kind::Pokemon => {
            let has_ability = matches!(
                file.map(|def| &def.effect),
                Some(CardEffect::Pokemon(PokemonEffect { ability: Some(_), .. }))
            );
            let has_continuous = file.is_some_and(|def| {
                def.continuous
                    .iter()
                    .any(|m| !matches!(m.source, Source::Attack(_)))
            });
            out.extend(card.abilities.iter().map(|a| Part {
                name: Some(a.name.as_str()),
                affects: Affects::Script(When::Turn),
                applied: has_ability || has_continuous,
            }));
            out.extend(card.attacks.iter().enumerate().map(|(i, a)| Part {
                name: Some(a.name.as_str()),
                affects: Affects::Script(When::Attack),
                applied: attack_script(card, i).is_some(),
            }));
        }
        Kind::Trainer => out.push(Part {
            name: None,
            affects: Affects::Script(When::Turn),
            applied: file.is_some_and(|def| {
                def.effect.script().is_some() || matches!(def.effect, CardEffect::Tool | CardEffect::Stadium)
            }),
        }),
        Kind::Energy => out.push(Part {
            name: None,
            affects: Affects::Script(When::Turn),
            applied: !energy_may_provide(card).is_empty(),
        }),
    }
    for m in file.iter().flat_map(|def| &def.continuous) {
        let name = match (card.kind, m.source) {
            (Kind::Pokemon, Source::Attack(attack)) => Some(attack),
            (Kind::Pokemon, _) => card.abilities.first().map(|a| a.name.as_str()),
            _ => None,
        };
        out.push(match &m.kind {
            ContinuousKind::Modifier(kind) => {
                let value = kind.value();
                Part {
                    name,
                    affects: Affects::Value(value),
                    applied: value.applied(),
                }
            }
            // Restrictions are applied from M6b 04: they decide which commands are legal.
            ContinuousKind::Restriction(_) => Part {
                name,
                affects: Affects::Script(When::Turn),
                applied: true,
            },
        });
    }
    for (name, script) in scripts(card, file.map(|def| &def.effect)) {
        let mut declared = Vec::new();
        this_turn(&script.steps, &mut declared);
        let in_force = |e: &ContinuousEffect| {
            card.kind == Kind::Trainer
                && script
                    .steps
                    .iter()
                    .any(|step| matches!(step, Effect::ThisTurn(top) if std::ptr::eq(&**top, e)))
        };
        out.extend(declared.into_iter().map(|e| match &e.kind {
            ContinuousKind::Modifier(kind) => Part {
                name,
                affects: Affects::Value(kind.value()),
                applied: in_force(e) && kind.value().applied(),
            },
            ContinuousKind::Restriction(_) => Part {
                name,
                affects: Affects::Script(When::Turn),
                applied: in_force(e),
            },
        }));
    }
    out
}

/// The card file's scripts, each with the part's name: a Trainer's (no name), a Pokémon's
/// Ability's and attacks'.
fn scripts<'c>(
    card: &'c Card,
    effect: Option<&'static CardEffect>,
) -> Vec<(Option<&'c str>, &'static super::Script)> {
    match effect {
        Some(CardEffect::Item(script) | CardEffect::Supporter(script)) => vec![(None, script)],
        Some(CardEffect::Pokemon(pokemon)) => {
            let ability = pokemon
                .ability
                .iter()
                .map(|a| (card.abilities.first().map(|a| a.name.as_str()), &a.script));
            let attacks = pokemon.attacks.iter().map(|(name, script)| {
                let name = card
                    .attacks
                    .iter()
                    .find(|a| a.name == *name)
                    .map(|a| a.name.as_str());
                (name, script)
            });
            ability.chain(attacks).collect()
        }
        _ => Vec::new(),
    }
}

/// The "During this turn" effects among the steps and the effects inside them.
fn this_turn<'e>(steps: &'e [Effect], out: &mut Vec<&'e ContinuousEffect>) {
    for step in steps {
        match step {
            Effect::ThisTurn(effect) => out.push(effect),
            Effect::When { then, .. } => this_turn(std::slice::from_ref(then), out),
            Effect::FlipCoin { heads: Some(heads) } => this_turn(std::slice::from_ref(heads), out),
            Effect::Modes(modes) => modes.iter().for_each(|mode| this_turn(mode, out)),
            _ => {}
        }
    }
}

/// The parts without their effect that an offered analysis reads.
pub fn missing<'c>(card: &'c Card, offered: &Offered) -> Vec<Part<'c>> {
    parts(card)
        .into_iter()
        .filter(|p| !p.applied && offered.reads(p.affects))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::cards;
    use crate::cards::{Review, Status, status, status_against, unsupported_parts};

    const WITH_DAMAGE: Offered = Offered {
        goals: &[
            GoalKind::InHand,
            GoalKind::InPlay,
            GoalKind::CanAttack,
            GoalKind::EnergyAttached,
            GoalKind::Damage,
        ],
        horizons: &[Horizon::ThisTurn],
    };

    fn card(print: &str) -> &'static Card {
        cards().of_print(print).unwrap()
    }

    #[test]
    fn the_damage_orders_kinds_are_applied_so_a_goal_that_reads_damage_keeps_them_supported() {
        // Brave Bangle (damage done), Mist Energy (prevention), M8 02.
        for print in ["WHT-80", "TEF-161"] {
            assert_eq!(status(card(print)), Status::Supported(Review::Draft), "{print}");
            assert_eq!(
                status_against(card(print), &WITH_DAMAGE),
                Status::Supported(Review::Draft),
                "{print}"
            );
        }
        for value in [
            ValueKind::DamageDone,
            ValueKind::DamageTaken,
            ValueKind::Prevent,
            ValueKind::Weakness,
            ValueKind::Resistance,
            ValueKind::PrizeCards,
        ] {
            assert!(value.applied(), "{value:?}");
        }
    }

    #[test]
    fn prize_card_modifiers_are_applied_so_a_goal_that_reads_damage_keeps_them_supported() {
        // Lillie's Pearl (a Tool's), Briar (a "during this turn" one), M8 03.
        for print in ["JTG-151", "PRE-100"] {
            assert_eq!(
                status_against(card(print), &WITH_DAMAGE),
                Status::Supported(Review::Draft),
                "{print}"
            );
        }
    }

    #[test]
    fn a_during_this_turn_damage_effect_is_not_applied_yet() {
        // Kieran's "During this turn, … 30 more damage to your opponent's Active Pokémon ex".
        assert_eq!(status_against(card("PRE-113"), &WITH_DAMAGE), Status::Unsupported);
    }

    #[test]
    fn an_hp_modifier_is_applied_so_a_goal_that_reads_damage_keeps_it_supported() {
        // Growing Grass Energy's +20 HP: Knock Outs read it (M8 01).
        let grass = card("POR-86");
        assert_eq!(status(grass), Status::Supported(Review::Draft));
        assert_eq!(
            status_against(grass, &WITH_DAMAGE),
            Status::Supported(Review::Draft)
        );
    }

    #[test]
    fn a_pokemon_with_attack_text_not_in_a_card_file_stays_unsupported() {
        // Flutter Mane SSP-96: Perplexing Transfer and Moonblast have text, no card file.
        let flutter = card("SSP-96");
        assert_eq!(status(flutter), Status::Unsupported);
        assert_eq!(
            unsupported_parts(flutter),
            vec!["Perplexing Transfer", "Moonblast"]
        );
    }

    #[test]
    fn attack_text_counts_because_the_setup_horizons_span_your_turn_1() {
        let attack = Affects::Script(When::Attack);
        assert!(!reads(attack, GoalKind::InHand, Horizon::ThisTurn));
        assert!(!reads(attack, GoalKind::CanAttack, Horizon::YourTurn1));
        assert!(reads(attack, GoalKind::InHand, Horizon::YourTurn2));
        assert!(reads(attack, GoalKind::EnergyAttached, Horizon::NextTurn));
        // Against only this turn's horizons, Flutter Mane would be supported.
        let this_turn = Offered {
            goals: OFFERED.goals,
            horizons: &[Horizon::ThisTurn, Horizon::YourTurn1],
        };
        assert_eq!(
            status_against(card("SSP-96"), &this_turn),
            Status::Supported(Review::Verified)
        );
    }

    #[test]
    fn a_cost_is_read_by_can_attack_this_turn_and_by_every_goal_after_an_attack() {
        let cost = Affects::Value(ValueKind::AttackCost);
        assert!(reads(cost, GoalKind::CanAttack, Horizon::ThisTurn));
        assert!(!reads(cost, GoalKind::InHand, Horizon::ThisTurn));
        assert!(reads(cost, GoalKind::InHand, Horizon::NextTurn));
    }

    #[test]
    fn a_trainer_without_a_card_file_is_unsupported_under_every_offered_horizon() {
        let blank = card(crate::cards::testing::BLANK_ITEM);
        for &h in OFFERED.horizons {
            assert!(
                OFFERED
                    .goals
                    .iter()
                    .all(|&g| reads(Affects::Script(When::Turn), g, h))
            );
        }
        assert_eq!(status(blank), Status::Unsupported);
    }
}
