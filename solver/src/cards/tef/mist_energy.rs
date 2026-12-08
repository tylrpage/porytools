// Mist Energy (TEF-161): "As long as this card is attached to a Pokémon, it provides {C}
// Energy. Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon
// this card is attached to. (Existing effects are not removed. Damage is not an effect.)"
// The prevention is declared (a continuous effect on the holder) and applied with the damage
// order (M8); until then it does nothing.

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
}
