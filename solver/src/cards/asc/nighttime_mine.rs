// Nighttime Mine (ASC-197): "Attacks used by each Tera Pokémon in play (both yours and your
// opponent's) cost {C} more."

card! {
    name: "Nighttime Mine",
    print: "ASC-197",
    review: Draft,
    stadium: attack_cost(more(&[Colorless])).to(each_pokemon_in_play().that(pokemon().tera())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};
    use crate::game::record::Contents;

    const MINE: &str = "ASC-197";
    const SEEDOT: &str = "TEF-3"; // Hang Down {C}{C}, not Tera
    const PIKACHU_EX: &str = "PRE-28"; // Tera, Tail Whap {C}
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn play_mine(s: &mut Session) {
        let card = in_hand(s, MINE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    fn verdict(s: &Session, attack: u8) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack })
            .map(|(_, v)| v)
    }

    #[test]
    fn a_tera_pokemons_cc_attack_needs_3_units() {
        let mut s = with_attached_and_hand(TERA_POKEMON, &[], &[FIGHTING, FIGHTING], &[MINE]);
        assert_eq!(verdict(&s, 0), Some(Ok(())));
        play_mine(&mut s);
        assert_eq!(verdict(&s, 0), Some(Err(Reason::AttackCostNotMet)));
        assert_eq!(
            s.submit(Command::Attack { attack: 0 }),
            Err(Reason::AttackCostNotMet)
        );

        let mut s = with_attached_and_hand(TERA_POKEMON, &[], &[FIGHTING, FIGHTING, FIGHTING], &[MINE]);
        play_mine(&mut s);
        assert_eq!(verdict(&s, 0), Some(Ok(())));
        attack(&mut s, 0);
        assert_checks(&s);
    }

    #[test]
    fn a_non_tera_pokemons_attack_cost_is_unchanged() {
        let mut s = with_attached_and_hand(SEEDOT, &[], &[FIGHTING, FIGHTING], &[MINE]);
        play_mine(&mut s);
        assert_eq!(verdict(&s, 1), Some(Ok(())));
        attack(&mut s, 1);
        assert_checks(&s);
    }

    #[test]
    fn the_opponents_tera_pokemon_pays_more_too() {
        let you: Contents = vec![(MINE.into(), 1), (MAKUHITA.into(), 59)];
        let them: Contents = vec![(PIKACHU_EX.into(), 1), (MAKUHITA.into(), 59)];
        let mut s = against(
            0,
            Side {
                deck: you,
                hand: &[MAKUHITA, MINE, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA],
                bench: 0,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
            Side {
                deck: them,
                hand: &[
                    PIKACHU_EX, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA,
                ],
                bench: 0,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
        );
        let cost = |s: &Session| crate::engine::continuous::attack_cost(s, 1, 0).unwrap();
        assert_eq!(cost(&s), vec!["Colorless"]);
        play_mine(&mut s);
        assert_eq!(cost(&s), vec!["Colorless", "Colorless"]);
        // Your Makuhita isn't Tera: its attack's cost is as printed.
        let printed = &cards().of_print(MAKUHITA).unwrap().attacks[0].cost;
        assert_eq!(
            &crate::engine::continuous::attack_cost(&s, 0, 0).unwrap(),
            printed
        );
        assert_checks(&s);
    }
}
