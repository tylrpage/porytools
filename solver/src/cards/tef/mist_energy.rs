// Mist Energy (TEF-161): "As long as this card is attached to a Pokémon, it provides {C}
// Energy. Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon
// this card is attached to. (Existing effects are not removed. Damage is not an effect.)"
// The prevention is declared with the continuous effects (M6b 02) and applied with the
// damage order (M8); until then it's blank.

card! {
    name: "Mist Energy",
    print: "TEF-161",
    review: Draft,
    energy: provides(Colorless),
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
