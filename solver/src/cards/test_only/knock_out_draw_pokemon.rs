// Knock Out Draw Test Pokémon (TEST-25), test-only: a Basic Pokémon with the Ability Final
// Draw, "Once during your turn, you may draw 2 cards. Then, this Pokémon is Knocked Out." It
// stands for an Ability that requires the Pokémon using it to Knock Out itself, what Psyduck's
// Damp takes away (`.knocks_out_itself()`). The Knock Out isn't a step yet: the tests read
// only whether the Ability can be used.

card! {
    name: "Knock Out Draw Test Pokémon",
    print: "TEST-25",
    review: Draft,
    ability: once_per_turn(draw(2)).knocks_out_itself(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};
    use crate::game::record::Contents;

    const PSYCHIC: &str = "MEE-5";

    #[test]
    fn with_no_damp_in_play_it_can_be_used() {
        let deck: Contents = vec![(KNOCK_OUT_DRAW_POKEMON.into(), 4), (PSYCHIC.into(), 56)];
        let hand = [
            KNOCK_OUT_DRAW_POKEMON,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        let verdict: Option<Result<(), Reason>> = s
            .legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, v)| v);
        assert_eq!(verdict, Some(Ok(())));
    }
}
