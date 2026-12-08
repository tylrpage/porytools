// Discount Test Pokémon (TEST-24), test-only: Discount Tackle {C}{C}{C}, 30: "This attack
// costs {C}{C} less."; Full Tackle {C}{C}{C}, 30. An attack's own cost text is a modifier
// sourced by that attack (`docs/engine.md`, "Cost modifiers").

card! {
    name: "Discount Test Pokémon",
    print: "TEST-24",
    review: Draft,
    continuous: attack_cost(less(&[Colorless, Colorless])).of_attack("Discount Tackle"),
    attack "Discount Tackle": Script::default(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};

    const FIGHTING: &str = "MEE-14";

    fn verdict(s: &Session, attack: u8) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack })
            .map(|(_, v)| v)
    }

    #[test]
    fn its_own_cost_text_changes_only_that_attack() {
        let mut s = with_attached(DISCOUNT_POKEMON, &[], &[FIGHTING]);
        assert_eq!(verdict(&s, 1), Some(Err(Reason::AttackCostNotMet)));
        assert_eq!(verdict(&s, 0), Some(Ok(())));
        attack(&mut s, 0);
        assert_checks(&s);
    }
}
