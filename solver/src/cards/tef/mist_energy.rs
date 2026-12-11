// Mist Energy (TEF-161): "As long as this card is attached to a Pokémon, it provides {C}
// Energy. Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon
// this card is attached to. (Existing effects are not removed. Damage is not an effect.)"
// The prevention is a continuous effect on the holder (M8 02): an attack's Special Condition
// on it does nothing, and a lockout on it as the Defending Pokémon doesn't start; its damage
// still counts. A lockout that started before Mist Energy was attached stays.

card! {
    name: "Mist Energy",
    print: "TEF-161",
    review: Draft,
    energy: provides(Colorless),
    continuous: prevent_effects_of_attacks(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason};

    const MIST: &str = "TEF-161";
    const RIOLU: &str = "SCR-81"; // Punch {F}{C}, Retreat Cost 1
    const FIGHTING: &str = "MEE-14";

    fn punch(s: &crate::engine::Session) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack: 0 })
            .map(|(_, v)| v)
    }

    #[test]
    fn it_declares_the_prevention_on_the_pokemon_it_is_attached_to() {
        use crate::engine::continuous::Source;
        use crate::engine::{ContinuousEffect, ContinuousKind, ModifierKind, Prevented, Role, Target};
        assert_eq!(
            super::def().continuous,
            vec![ContinuousEffect {
                source: Source::Attached,
                target: Target {
                    role: Role::Holder,
                    filter: None,
                    is: None,
                },
                condition: None,
                holder_is: None,
                when: None,
                kind: ContinuousKind::Modifier(ModifierKind::Prevent(Prevented::AttackEffects)),
            }]
        );
    }

    #[test]
    fn with_a_basic_fighting_energy_it_pays_punchs_colorless() {
        let mut s = with_attached(RIOLU, &[], &[FIGHTING, MIST]);
        assert_eq!(punch(&s), Some(Ok(())));
        attack(&mut s, 0);
        assert_checks(&s);
    }

    #[test]
    fn alone_it_does_not_pay_a_fighting_symbol() {
        // One unit for {F}{C}, and Colorless can't pay {F} anyway.
        let s = with_attached(RIOLU, &[], &[MIST]);
        assert_eq!(punch(&s), Some(Err(Reason::AttackCostNotMet)));
        let mut s = s;
        assert_eq!(
            s.submit(Command::Attack { attack: 0 }),
            Err(Reason::AttackCostNotMet)
        );
    }

    #[test]
    fn it_pays_a_retreat_cost() {
        let mut s = with_attached(RIOLU, &["MEG-72"], &[MIST]);
        let mist = s.state().players[0].active.as_ref().unwrap().attached[0];
        let to = s.state().players[0].bench[0].stack[0];
        s.submit(Command::Retreat { to }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].discard, vec![mist]);
        assert_checks(&s);
    }

    mod prevention {
        use crate::cards::testing::*;
        use crate::engine::{Command, Outcome, Pause, Reason, Session};
        use crate::game::action::{ChangeKind, ConditionKind};

        const MIST: &str = "TEF-161";
        const GLIGAR: &str = "PFL-49"; // Poison Jab {F}: 10, "… is now Poisoned."
        const BUDEW: &str = "ASC-16"; // 30 HP, Retreat Cost 0
        const MAKUHITA: &str = "MEG-72";
        const FIGHTING: &str = "MEE-14";

        /// Going second, Gligar Active with {F} against Budew, with Mist Energy attached when
        /// `mist`.
        fn poison_jab(mist: bool) -> Vec<ChangeKind> {
            let s = facing_going_second(&[GLIGAR, FIGHTING], 0, &[BUDEW, MIST], 0);
            let s = with_on_active(&s, 0, &[FIGHTING]);
            let mut s = if mist { with_on_active(&s, 1, &[MIST]) } else { s };
            let changes = attack(&mut s, 0);
            assert_checks(&s);
            changes
        }

        #[test]
        fn poison_jab_does_its_damage_but_the_poison_is_prevented() {
            let without = poison_jab(false);
            let ChangeKind::Damage { pokemon: budew, .. } = without[0] else {
                panic!("{without:?}");
            };
            assert_eq!(
                without,
                [
                    ChangeKind::Damage {
                        pokemon: budew,
                        amount: 10
                    },
                    ChangeKind::Condition {
                        pokemon: budew,
                        add: Some(ConditionKind::Poisoned),
                        remove: None
                    }
                ]
            );
            assert_eq!(
                poison_jab(true),
                [ChangeKind::Damage {
                    pokemon: budew,
                    amount: 10
                }]
            );
        }

        /// Going second, Clinging Test Pokémon against Budew (Makuhita on their Bench, Mist
        /// Energy attached to Budew when `mist`, else in their hand): Clinging Bite ("the
        /// Defending Pokémon can't retreat"), then their turn's draw.
        fn after_clinging_bite(mist: bool) -> Session<'static> {
            let s = facing_going_second(&[CLINGING_POKEMON], 0, &[BUDEW, MAKUHITA, MIST], 1);
            let mut s = if mist { with_on_active(&s, 1, &[MIST]) } else { s };
            attack(&mut s, 0);
            s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
            assert_eq!(s.pause(), &Pause::Commands(1));
            s
        }

        fn retreat(s: &mut Session) -> Result<(), Reason> {
            let to = s.state().players[1].bench[0].stack[0];
            s.submit(Command::Retreat { to })
        }

        #[test]
        fn a_lockout_on_the_defending_pokemon_is_prevented() {
            let mut s = after_clinging_bite(true);
            assert_eq!(retreat(&mut s), Ok(()));
            assert_checks(&s);
        }

        #[test]
        fn attached_after_the_attack_it_does_not_remove_the_lockout() {
            let mut s = after_clinging_bite(false);
            let mist = s.state().players[1]
                .hand
                .iter()
                .copied()
                .find(|&id| s.state().print_of(id) == Some(MIST))
                .unwrap();
            let onto = s.state().players[1].active.as_ref().unwrap().stack[0];
            s.submit(Command::AttachEnergy { card: mist, onto }).unwrap();
            assert_eq!(retreat(&mut s), Err(Reason::RetreatLockedOut));
            assert_checks(&s);
        }
    }
}
