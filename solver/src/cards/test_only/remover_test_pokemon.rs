// Remover Test Pokémon (TEST-26), test-only: a Basic Pokémon with the Ability Hush, "As long
// as this Pokémon is in the Active Spot, your opponent's Active Pokémon has no Abilities." No
// exception, unlike Flutter Mane's Midnight Fluttering, so two facing each other would remove
// each other: `Unsupported`, never a guess (`docs/engine.md`, "Restrictions").

card! {
    name: "Remover Test Pokémon",
    print: "TEST-26",
    review: Draft,
    continuous: no_abilities().to(opponents_active()).while_holder(in_the_active_spot()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{EngineError, Pause};
    use crate::game::action::ChangeKind;
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";

    fn side(deck: &[(&str, u32)]) -> Contents {
        deck.iter().map(|(p, n)| ((*p).into(), *n)).collect()
    }

    #[test]
    fn two_facing_each_other_are_unsupported() {
        // Their Remover starts on the Bench, so the session reaches your commands; then it
        // switches into the Active Spot.
        let s = against(
            0,
            Side {
                deck: side(&[(REMOVER_POKEMON, 1), (MAKUHITA, 59)]),
                hand: &[
                    REMOVER_POKEMON,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                ],
                bench: 0,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
            Side {
                deck: side(&[(REMOVER_POKEMON, 1), (MAKUHITA, 59)]),
                hand: &[
                    MAKUHITA,
                    REMOVER_POKEMON,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                    MAKUHITA,
                ],
                bench: 1,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
        );
        let theirs = s.state().players[1].bench[0].stack[0];
        let s = with_changes(
            &s,
            vec![ChangeKind::Switch {
                player: 1,
                bench: theirs,
            }],
        );
        assert!(
            matches!(s.pause(), Pause::Stopped(EngineError::Unsupported(_))),
            "{:?}",
            s.pause()
        );
    }
}
