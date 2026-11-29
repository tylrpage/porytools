// Gligar (PFL-49), Poison Jab {F}, 10: "Your opponent's Active Pokémon is now Poisoned."

card! {
    name: "Gligar",
    print: "PFL-49",
    review: Draft,
    attack "Poison Jab": opponents_active_is_now(Poisoned),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::{ChangeKind, ConditionKind};
    use crate::game::state::Conditions;

    const GLIGAR: &str = "PFL-49";
    const FIGHTING: &str = "MEE-6";

    #[test]
    fn poison_jab_does_10_and_poisons_the_opponents_active() {
        let mut s = attacker_ready(GLIGAR, FIGHTING, 1);
        let target = opponents_active(&s);

        assert_eq!(
            attack(&mut s, 0),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 10
                },
                ChangeKind::Condition {
                    pokemon: target,
                    add: Some(ConditionKind::Poisoned),
                    remove: None
                },
            ]
        );
        assert_eq!(
            opponents_conditions(&s),
            Conditions {
                rotation: None,
                poisoned: true,
                burned: false
            }
        );
        assert_checks(&s);
    }

    #[test]
    fn poisoned_stacks_with_burned_and_asleep() {
        let s = attacker_ready(GLIGAR, FIGHTING, 1);
        let target = opponents_active(&s);
        let mut s = with_conditions(&s, target, &[ConditionKind::Burned, ConditionKind::Asleep]);

        attack(&mut s, 0);
        assert_eq!(
            opponents_conditions(&s),
            Conditions {
                rotation: Some(ConditionKind::Asleep),
                poisoned: true,
                burned: true
            }
        );
    }
}
