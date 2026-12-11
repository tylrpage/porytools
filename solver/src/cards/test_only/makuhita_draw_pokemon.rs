// Makuhita Draw Pokémon (TEST-35), test-only: a Basic Pokémon with the Ability "Once during
// your turn, if you have Makuhita in play, you may draw 2 cards." A drawing out that requires
// a vanilla Basic in play, so the line rules' tests show a Basic an out requires is no thin
// (Lunar Cycle's Solrock is used as blank, `USED_AS_BLANK`; ticket M6b 51).

card! {
    name: "Makuhita Draw Pokémon",
    print: "TEST-35",
    review: Draft,
    ability: once_per_turn(provided(in_play_named("Makuhita")).then(draw(2))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};
    use crate::game::record::Contents;

    const PSYCHIC: &str = "MEE-5";
    const MAKUHITA: &str = "MEG-72";

    #[test]
    fn with_makuhita_in_play_it_draws_2_and_without_it_cant_be_used() {
        let deck: Contents = vec![
            (MAKUHITA_DRAW_POKEMON.into(), 1),
            (MAKUHITA.into(), 1),
            (PSYCHIC.into(), 58),
        ];
        let hand = [
            MAKUHITA_DRAW_POKEMON,
            MAKUHITA,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        let verdict = |s: &crate::engine::Session| {
            s.legal_commands()
                .into_iter()
                .find(|(c, _)| *c == Command::UseAbility { pokemon })
                .map(|(_, v)| v)
        };
        assert_eq!(verdict(&s), Some(Err(Reason::ConditionNotMet)));
        let makuhita = in_hand(&s, MAKUHITA)[0];
        s.submit(Command::PlayBasic { card: makuhita }).unwrap();
        let before = s.state().players[0].hand.len();
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s.roll().unwrap();
        assert_eq!(s.state().players[0].hand.len(), before + 2);
        assert_checks(&s);
    }
}
