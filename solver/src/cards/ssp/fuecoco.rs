// Fuecoco (SSP-29), Heat Burn {R}{C}, 20: "Your opponent's Active Pokémon is now Burned."

card! {
    name: "Fuecoco",
    print: "SSP-29",
    review: Draft,
    attack "Heat Burn": opponents_active_is_now(Burned),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::{ChangeKind, ConditionKind};
    use crate::game::state::Conditions;

    const FUECOCO: &str = "SSP-29";
    const FIRE: &str = "MEE-2";

    #[test]
    fn heat_burn_does_20_and_burns_the_opponents_active() {
        let mut s = attacker_ready(FUECOCO, FIRE, 2);
        let target = opponents_active(&s);

        assert_eq!(
            attack(&mut s, 0),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 20
                },
                ChangeKind::Condition {
                    pokemon: target,
                    add: Some(ConditionKind::Burned),
                    remove: None
                },
            ]
        );
        assert_eq!(
            opponents_conditions(&s),
            Conditions {
                rotation: None,
                poisoned: false,
                burned: true
            }
        );
        assert_checks(&s);
    }
}
