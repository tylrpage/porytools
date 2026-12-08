// Psyduck (ASC-39), Ability Damp: "Pokémon in play (both yours and your opponent's) lose any
// Ability that requires the Pokémon using it to Knock Out itself." A restriction on each
// Pokémon in play that takes away only Abilities whose card file marks them
// `.knocks_out_itself()`, worked out with the other Ability removers (`docs/engine.md`,
// "Restrictions"). Its attack, Ram, has no text.

card! {
    name: "Psyduck",
    print: "ASC-39",
    review: Draft,
    continuous: no_knock_out_itself_abilities().to(each_pokemon_in_play()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};
    use crate::game::Id;

    const PSYDUCK: &str = "ASC-39";
    const FLUTTER_MANE: &str = "PRE-43";
    const MAKUHITA: &str = "MEG-72";

    fn ability(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, v)| v)
    }

    fn benched(s: &Session, i: usize) -> Id {
        s.state().players[0].bench[i].stack[0]
    }

    #[test]
    fn their_psyduck_takes_away_your_ability_that_knocks_out_itself_and_nothing_else() {
        let s = facing(
            &[MAKUHITA, KNOCK_OUT_DRAW_POKEMON, DRAW_2_POKEMON],
            2,
            &[PSYDUCK],
            0,
        );
        assert_eq!(
            ability(&s, benched(&s, 0)),
            Some(Err(Reason::KnockOutAbilityLost))
        );
        assert_eq!(
            s.clone().submit(Command::UseAbility {
                pokemon: benched(&s, 0)
            }),
            Err(Reason::KnockOutAbilityLost)
        );
        assert_eq!(ability(&s, benched(&s, 1)), Some(Ok(())));
    }

    #[test]
    fn from_their_bench_too() {
        let s = facing(&[MAKUHITA, KNOCK_OUT_DRAW_POKEMON], 1, &[MAKUHITA, PSYDUCK], 1);
        assert_eq!(
            ability(&s, benched(&s, 0)),
            Some(Err(Reason::KnockOutAbilityLost))
        );
    }

    #[test]
    fn your_own_psyduck_damps_your_pokemon() {
        let s = facing(&[PSYDUCK, KNOCK_OUT_DRAW_POKEMON], 1, &[MAKUHITA], 0);
        assert_eq!(
            ability(&s, benched(&s, 0)),
            Some(Err(Reason::KnockOutAbilityLost))
        );
    }

    #[test]
    fn your_active_flutter_mane_facing_their_active_psyduck_stops_damp() {
        // Midnight Fluttering removes their Active's Abilities, Damp with them; Damp doesn't
        // touch Midnight Fluttering (it doesn't Knock Out itself), so it works.
        let s = facing(&[FLUTTER_MANE, KNOCK_OUT_DRAW_POKEMON], 1, &[PSYDUCK], 0);
        assert_eq!(ability(&s, benched(&s, 0)), Some(Ok(())));
    }

    #[test]
    fn their_active_flutter_mane_stops_your_active_psyducks_damp() {
        let s = facing(&[PSYDUCK, KNOCK_OUT_DRAW_POKEMON], 1, &[FLUTTER_MANE], 0);
        assert_eq!(ability(&s, benched(&s, 0)), Some(Ok(())));
    }
}
