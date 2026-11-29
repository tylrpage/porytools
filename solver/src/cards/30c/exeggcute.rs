// Exeggcute (30C-1), Hypnosis {C}: "Your opponent's Active Pokémon is now Asleep."

card! {
    name: "Exeggcute",
    print: "30C-1",
    review: Draft,
    attack "Hypnosis": opponents_active_is_now(Asleep),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::{ChangeKind, ConditionKind};
    use crate::game::state::Conditions;

    const EXEGGCUTE: &str = "30C-1";
    const GRASS: &str = "MEE-1";

    #[test]
    fn hypnosis_does_no_damage_and_puts_the_opponents_active_to_sleep() {
        let mut s = attacker_ready(EXEGGCUTE, GRASS, 1);
        let target = opponents_active(&s);

        assert_eq!(
            attack(&mut s, 0),
            [ChangeKind::Condition {
                pokemon: target,
                add: Some(ConditionKind::Asleep),
                remove: None
            }]
        );
        assert_eq!(
            opponents_conditions(&s),
            Conditions {
                rotation: Some(ConditionKind::Asleep),
                poisoned: false,
                burned: false
            }
        );
        assert_checks(&s);
    }

    #[test]
    fn asleep_replaces_paralyzed() {
        let s = attacker_ready(EXEGGCUTE, GRASS, 1);
        let target = opponents_active(&s);
        let mut s = with_conditions(&s, target, &[ConditionKind::Paralyzed]);

        attack(&mut s, 0);
        assert_eq!(opponents_conditions(&s).rotation, Some(ConditionKind::Asleep));
    }
}
