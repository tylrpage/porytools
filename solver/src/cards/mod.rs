//! Card effects ([ADR 0002](../../docs/adr/0002-card-effects-as-rust.md), `docs/engine.md`,
//! "Card files"): one file per card under `<set>/`, named after the card and keyed by its
//! display print (`id` in `cards.json`), holding the effect in the `card!` DSL and the
//! card's tests. The DSL's words are in `dsl.rs`; they build plain-data engine steps.

/// One card's effect. Expands to `def()`, which this module's registry lists:
///
/// ```ignore
/// card! {
///     name: "Poké Pad",
///     print: "30C-126",
///     review: Draft,
///     item: search(Deck, pokemon().without_rule_box(), up_to(1), Hand)
///         .reveal()
///         .then(shuffle_deck()),
/// }
/// ```
///
/// A Supporter's effect is `supporter: …` instead of `item: …`; a Pokémon's activated Ability
/// is `ability: …` (an `Ability`, e.g. `once_per_turn(script)`).
macro_rules! card {
    (@def $name:literal, $print:literal, $review:ident, $kind:ident, $script:expr) => {
        pub(crate) fn def() -> $crate::cards::CardDef {
            #[allow(unused_imports)]
            use $crate::cards::dsl::*;
            $crate::cards::CardDef {
                name: $name,
                print: $print,
                review: $crate::cards::Review::$review,
                effect: $crate::cards::CardEffect::$kind(::core::convert::Into::into($script)),
            }
        }
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        item: $script:expr $(,)?
    ) => {
        card!(@def $name, $print, $review, Item, $script);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        supporter: $script:expr $(,)?
    ) => {
        card!(@def $name, $print, $review, Supporter, $script);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        ability: $ability:expr $(,)?
    ) => {
        card!(@def $name, $print, $review, Ability, $ability);
    };
}

pub mod dsl;
#[cfg(test)]
pub(crate) mod testing;

mod asc;
mod meg;
mod por;
mod pre;
#[path = "30c/mod.rs"]
mod set_30c;
mod ssp;

use std::collections::HashMap;
use std::sync::OnceLock;

pub use dsl::{Ability, Script};

/// Every card file.
const ALL: &[fn() -> CardDef] = &[
    asc::boss_s_orders::def,
    asc::buddy_buddy_poffin::def,
    set_30c::poke_pad::def,
    set_30c::switch::def,
    set_30c::ultra_ball::def,
    asc::lillies_determination::def,
    meg::rare_candy::def,
    pre::dudunsparce::def,
    por::meowth_ex::def,
    ssp::precious_trolley::def,
];

/// A card file's effect, keyed by the card's display print.
#[derive(Clone, Debug, PartialEq)]
pub struct CardDef {
    pub name: &'static str,
    pub print: &'static str,
    pub review: Review,
    pub effect: CardEffect,
}

/// Whether the owner has checked the card's effect (`docs/engine.md`, "Status").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review {
    Verified,
    /// Live, but not yet reviewed by the owner.
    Draft,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardEffect {
    /// An Item: played from the hand, its script runs, then it goes to the discard pile.
    Item(Script),
    /// A Supporter: as an Item, but one per turn and not on the first player's turn 1.
    Supporter(Script),
    /// A Pokémon's activated Ability: a command while it's in play (`docs/engine.md`,
    /// "Effect kinds").
    Ability(Ability),
}

impl CardEffect {
    pub fn script(&self) -> &Script {
        match self {
            CardEffect::Item(script) | CardEffect::Supporter(script) => script,
            CardEffect::Ability(ability) => &ability.script,
        }
    }
}

/// The effect of the card with this display print, if it has a card file.
pub fn of(print: &str) -> Option<&'static CardDef> {
    static DEFS: OnceLock<HashMap<&'static str, CardDef>> = OnceLock::new();
    DEFS.get_or_init(|| ALL.iter().map(|def| def()).map(|d| (d.print, d)).collect())
        .get(print)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_file_is_keyed_by_a_display_print_with_its_name() {
        let cards = testing::cards();
        for def in ALL.iter().map(|def| def()) {
            let card = cards
                .of_print(def.print)
                .unwrap_or_else(|| panic!("{} isn't in cards.json", def.print));
            assert_eq!(
                card.id, def.print,
                "{} isn't {}'s display print",
                def.print, def.name
            );
            assert_eq!(card.name, def.name);
        }
    }

    #[test]
    fn ultra_ball_and_poke_pad_are_drafts() {
        for print in ["30C-128", "30C-126"] {
            assert_eq!(of(print).map(|d| d.review), Some(Review::Draft));
        }
    }

    #[test]
    fn only_a_trainer_with_a_card_file_is_played_from_the_hand() {
        use crate::engine::{Command, Reason};
        const MAKUHITA: &str = "MEG-72";
        const FIGHTING: &str = "MEE-14";
        const GRAVITY_MOUNTAIN: &str = "SSP-177";
        let deck = vec![
            (MAKUHITA.into(), 4),
            (FIGHTING.into(), 52),
            (GRAVITY_MOUNTAIN.into(), 4),
        ];
        let hand = [
            MAKUHITA,
            MAKUHITA,
            GRAVITY_MOUNTAIN,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = testing::your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let makuhita = testing::in_hand(&s, MAKUHITA)[0];
        let energy = testing::in_hand(&s, FIGHTING)[0];
        let stadium = testing::in_hand(&s, GRAVITY_MOUNTAIN)[0];
        let offered = |s: &crate::engine::Session, card| {
            s.legal_commands()
                .into_iter()
                .find(|(c, _)| *c == Command::PlayCard { card })
                .map(|(_, verdict)| verdict)
        };
        // Only Trainers are offered; a Trainer without a card file isn't supported yet.
        assert_eq!(offered(&s, makuhita), None);
        assert_eq!(offered(&s, energy), None);
        assert_eq!(offered(&s, stadium), Some(Err(Reason::CardUnsupported)));
        assert_eq!(
            s.submit(Command::PlayCard { card: energy }),
            Err(Reason::NotATrainer)
        );
        assert_eq!(
            s.submit(Command::PlayCard { card: makuhita }),
            Err(Reason::NotATrainer)
        );
        assert_eq!(
            s.submit(Command::PlayCard { card: stadium }),
            Err(Reason::CardUnsupported)
        );
    }
}
