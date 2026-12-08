//! Card behaviour worked out from a card's data in `cards.json`, for cards with no card file
//! (`docs/engine.md`, "Card files"): vanilla attacks and Basic Energy, and attack text that
//! exactly matches an approved template. Nothing here is stored: it's worked out from the
//! card data the engine is given, so the WASM build carries no card data.

use super::Script;
use super::dsl::*;

/// The effect of an attack's text, if the whole text is an approved template's.
pub(super) fn attack_template(text: &str) -> Option<Script> {
    special_condition(text)
}

/// "Your opponent's Active Pokémon is now Asleep." (or Burned, Confused, Paralyzed,
/// Poisoned), and nothing else.
fn special_condition(text: &str) -> Option<Script> {
    let condition = match text.strip_prefix("Your opponent's Active Pokémon is now ")? {
        "Asleep." => Asleep,
        "Burned." => Burned,
        "Confused." => Confused,
        "Paralyzed." => Paralyzed,
        "Poisoned." => Poisoned,
        _ => return None,
    };
    Some(opponents_active_is_now(condition).into())
}

#[cfg(test)]
mod tests {
    use crate::card_data::{Card, Damage, Kind};
    use crate::cards::testing::cards;
    use crate::cards::{Review, Status, energy_provided, status};

    /// The glossary's vanilla Pokémon: every attack has printed damage and no text, and the
    /// card has no Ability or rules text.
    fn is_vanilla(card: &Card) -> bool {
        card.kind == Kind::Pokemon
            && card.abilities.is_empty()
            && card.rules.is_empty()
            && card
                .attacks
                .iter()
                .all(|a| a.text.is_empty() && matches!(a.damage, Some(Damage::Flat(_))))
    }

    #[test]
    fn every_vanilla_pokemon_is_supported_and_verified() {
        let all = cards();
        let vanilla: Vec<&Card> = all.iter().filter(|c| is_vanilla(c)).collect();
        assert!(vanilla.len() > 300, "{}", vanilla.len());
        for card in vanilla {
            assert_eq!(
                status(card),
                Status::Supported(Review::Verified),
                "{} ({})",
                card.name,
                card.id
            );
        }
    }

    #[test]
    fn a_pokemon_with_an_attack_with_text_or_an_ability_is_not_vanilla() {
        let all = cards();
        // Charcadet: Light Punch 10, and Flamethrower 70 "Discard an Energy from this Pokémon."
        // Eevee ex: the Rainbow DNA Ability, and Coruscating Quartz 200.
        // Beheeyem: Cosmic Beatdown 20× "This attack does 20 damage for each of your Pokémon
        // in play."
        for print in ["SSP-33", "PRE-75", "TEF-74"] {
            let card = all.of_print(print).unwrap();
            assert_eq!(status(card), Status::Unsupported, "{}", card.name);
        }
    }

    #[test]
    fn a_vanilla_pokemon_attacks_with_no_card_file() {
        use crate::cards::testing::{attack, attacker_ready, opponents_active};
        use crate::game::action::ChangeKind;
        // Grookey (TWM-14): Smash Kick {G} 10, Branch Poke {G}{G} 30, no card file.
        const GROOKEY: &str = "TWM-14";
        const GRASS: &str = "MEE-1";
        assert!(crate::cards::of(GROOKEY).is_none());
        let mut s = attacker_ready(GROOKEY, GRASS, 2);
        let target = opponents_active(&s);
        assert_eq!(
            attack(&mut s, 1),
            [ChangeKind::Damage {
                pokemon: target,
                amount: 30
            }]
        );
    }

    #[test]
    fn every_basic_energy_is_supported_verified_and_provides_its_type() {
        let energies: Vec<&Card> = cards()
            .iter()
            .filter(|c| c.kind == Kind::Energy && c.basic)
            .collect();
        // Grass, Fire, Water, Lightning, Psychic, Fighting, Darkness, Metal.
        assert_eq!(energies.len(), 8);
        for card in energies {
            let named = card
                .name
                .strip_prefix("Basic ")
                .and_then(|n| n.strip_suffix(" Energy"))
                .unwrap();
            assert_eq!(status(card), Status::Supported(Review::Verified), "{}", card.name);
            let holder = cards().of_print("MEG-76").unwrap();
            let units = energy_provided(card, holder);
            assert_eq!(units.len(), 1, "{}", card.name);
            assert_eq!(units[0].0.len(), 1, "{}", card.name);
            assert_eq!(units[0].0[0].name(), named, "{}", card.name);
        }
    }

    #[test]
    fn a_special_energy_without_a_card_file_provides_nothing_and_is_unsupported() {
        // Jet Energy (PAL-190): "As long as this card is attached to a Pokémon, it provides
        // {C} Energy. When you attach this card from your hand to 1 of your Benched Pokémon,
        // switch that Pokémon with your Active Pokémon."
        let card = cards().named("Jet Energy")[0];
        assert_eq!(status(card), Status::Unsupported);
        let holder = cards().of_print("MEG-76").unwrap();
        assert_eq!(energy_provided(card, holder), Vec::new());
    }

    /// Your `attacker` (no card file) attacks the passive opponent's placeholder with its
    /// first attack, one `energy` attached: its changes and the placeholder's conditions.
    fn first_attack(
        attacker: &str,
        energy: &str,
    ) -> (
        Vec<crate::game::action::ChangeKind>,
        crate::game::state::Conditions,
    ) {
        use crate::cards::testing::{attack, attacker_ready, opponents_conditions};
        assert!(crate::cards::of(attacker).is_none());
        let mut s = attacker_ready(attacker, energy, 1);
        let changes = attack(&mut s, 0);
        (changes, opponents_conditions(&s))
    }

    #[test]
    fn an_attack_whose_whole_text_gives_a_special_condition_is_a_template() {
        use crate::cards::testing::{attacker_ready, opponents_active};
        use crate::game::action::{ChangeKind, ConditionKind::*};
        use crate::game::state::Conditions;
        let target = opponents_active(&attacker_ready("TEF-45", "MEE-3", 1));
        let damage = ChangeKind::Damage {
            pokemon: target,
            amount: 10,
        };
        let condition = |c| ChangeKind::Condition {
            pokemon: target,
            add: Some(c),
            remove: None,
        };
        let only = |rotation, poisoned, burned| Conditions {
            rotation,
            poisoned,
            burned,
        };
        // Snom (TEF-45), Powder Snow {W} 10: "Your opponent's Active Pokémon is now Asleep."
        assert_eq!(
            first_attack("TEF-45", "MEE-3"),
            (
                vec![damage.clone(), condition(Asleep)],
                only(Some(Asleep), false, false)
            )
        );
        // Vulpix (CRI-8), Singe {R}: "… is now Burned."
        assert_eq!(
            first_attack("CRI-8", "MEE-2"),
            (vec![condition(Burned)], only(None, false, true))
        );
        // Swablu (SSP-148), Disarming Voice {C} 10: "… is now Confused."
        assert_eq!(
            first_attack("SSP-148", "MEE-3"),
            (
                vec![damage, condition(Confused)],
                only(Some(Confused), false, false)
            )
        );
        // Venipede (TWM-115), Spit Poison {D}: "… is now Poisoned."
        assert_eq!(
            first_attack("TWM-115", "MEE-7"),
            (vec![condition(Poisoned)], only(None, true, false))
        );
        for print in ["TEF-45", "CRI-8", "SSP-148", "TWM-115"] {
            let card = cards().of_print(print).unwrap();
            assert_eq!(status(card), Status::Supported(Review::Verified), "{print}");
        }
    }

    #[test]
    fn the_special_condition_template_matches_only_its_exact_text() {
        use crate::cards::attack_script;
        const EXACT: [&str; 5] = [
            "Your opponent's Active Pokémon is now Asleep.",
            "Your opponent's Active Pokémon is now Burned.",
            "Your opponent's Active Pokémon is now Confused.",
            "Your opponent's Active Pokémon is now Paralyzed.",
            "Your opponent's Active Pokémon is now Poisoned.",
        ];
        let (mut matched, mut near_misses) = (0, 0);
        for card in cards().iter().filter(|c| crate::cards::of(&c.id).is_none()) {
            for (i, attack) in card.attacks.iter().enumerate() {
                if !attack.text.starts_with("Your opponent's Active Pokémon is now ")
                    || !matches!(attack.damage, None | Some(Damage::Flat(_)))
                {
                    continue;
                }
                let exact = EXACT.contains(&attack.text.as_str());
                assert_eq!(
                    attack_script(card, i).is_some(),
                    exact,
                    "{} ({}) {}: {:?}",
                    card.name,
                    card.id,
                    attack.name,
                    attack.text
                );
                if exact { matched += 1 } else { near_misses += 1 }
            }
        }
        assert!(matched > 50 && near_misses > 20, "{matched} {near_misses}");
    }

    #[test]
    fn near_miss_text_is_not_the_template() {
        // Ninetales (TWM-27), Eerie Glow: "… is now Burned and Confused."
        // Crobat (SFA-29), Poison Fang: "… is now Poisoned. During Pokémon Checkup, put 2
        // damage counters on that Pokémon instead of 1."
        // Ariados (POR-2), Poison Ring: "… is now Poisoned. During your opponent's next turn,
        // that Pokémon can't retreat."
        for print in ["TWM-27", "SFA-29", "POR-2"] {
            let card = cards().of_print(print).unwrap();
            assert_eq!(status(card), Status::Unsupported, "{}", card.name);
        }
    }

    #[test]
    fn a_near_miss_attack_is_rejected_as_unsupported() {
        use crate::cards::testing::attacker_ready;
        use crate::engine::{Command, Reason};
        // Pecharunt (PR-SV-129), Poison Chain {D}{C} 10: "Your opponent's Active Pokémon is
        // now Poisoned. During your opponent's next turn, that Pokémon can't retreat."
        let mut s = attacker_ready("PR-SV-129", "MEE-7", 2);
        assert_eq!(
            s.submit(Command::Attack { attack: 0 }),
            Err(Reason::AttackUnsupported)
        );
    }
}
