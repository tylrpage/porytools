// Mr. Mime (TEF-63), Eerie Wave {P}, 20: "Your opponent's Active Pokémon is now Confused."
// Its other attack, Look-Alike Show, isn't supported yet.
// Kept as a test of the Confused attack (owner, 2026-11-29): the card stays unsupported
// until Look-Alike Show can be built.

card! {
    name: "Mr. Mime",
    print: "TEF-63",
    review: Draft,
    attack "Eerie Wave": opponents_active_is_now(Confused),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};
    use crate::game::action::{ChangeKind, ConditionKind};
    use crate::game::state::Conditions;

    const MR_MIME: &str = "TEF-63";
    const PSYCHIC: &str = "MEE-5";

    #[test]
    fn eerie_wave_does_20_and_confuses_the_opponents_active() {
        let mut s = attacker_ready(MR_MIME, PSYCHIC, 1);
        let target = opponents_active(&s);

        assert_eq!(
            attack(&mut s, 1),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 20
                },
                ChangeKind::Condition {
                    pokemon: target,
                    add: Some(ConditionKind::Confused),
                    remove: None
                },
            ]
        );
        assert_eq!(opponents_conditions(&s).rotation, Some(ConditionKind::Confused));
        assert_checks(&s);
    }

    #[test]
    fn confused_replaces_asleep_and_poisoned_and_burned_stay() {
        let s = attacker_ready(MR_MIME, PSYCHIC, 1);
        let target = opponents_active(&s);
        let mut s = with_conditions(
            &s,
            target,
            &[
                ConditionKind::Asleep,
                ConditionKind::Poisoned,
                ConditionKind::Burned,
            ],
        );

        attack(&mut s, 1);
        assert_eq!(
            opponents_conditions(&s),
            Conditions {
                rotation: Some(ConditionKind::Confused),
                poisoned: true,
                burned: true
            }
        );
    }

    #[test]
    fn look_alike_show_is_not_supported_yet() {
        let mut s = attacker_ready(MR_MIME, PSYCHIC, 1);
        assert_eq!(
            s.submit(Command::Attack { attack: 0 }),
            Err(Reason::AttackUnsupported)
        );
    }
}
