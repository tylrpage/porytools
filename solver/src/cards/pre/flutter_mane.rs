// Flutter Mane (PRE-43), Ability Midnight Fluttering: "As long as this Pokémon is in the Active
// Spot, your opponent's Active Pokémon has no Abilities, except for Midnight Fluttering." A
// restriction worked out first, with the other Ability removers (`docs/engine.md`,
// "Restrictions"). Its attack Hex Hurl ("Put 2 damage counters on your opponent's Benched
// Pokémon in any way you like.") has no effect yet: an attack gap.

card! {
    name: "Flutter Mane",
    print: "PRE-43",
    review: Draft,
    continuous: no_abilities_except("Midnight Fluttering")
        .to(opponents_active())
        .while_holder(in_the_active_spot()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::Id;

    const FLUTTER_MANE: &str = "PRE-43";
    const MAKUHITA: &str = "MEG-72";

    fn ability(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, v)| v)
    }

    fn yours(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
    }

    #[test]
    fn their_active_flutter_mane_removes_your_actives_ability_but_not_your_benched_pokemons() {
        let s = facing(&[DRAW_2_POKEMON, DRAW_2_POKEMON], 1, &[FLUTTER_MANE], 0);
        let [active, benched] = yours(&s)[..] else {
            panic!()
        };
        assert_eq!(ability(&s, active), Some(Err(Reason::AbilitiesRemoved)));
        assert_eq!(
            s.clone().submit(Command::UseAbility { pokemon: active }),
            Err(Reason::AbilitiesRemoved)
        );
        assert_eq!(ability(&s, benched), Some(Ok(())));
    }

    #[test]
    fn on_their_bench_it_removes_nothing() {
        let s = facing(&[DRAW_2_POKEMON], 0, &[MAKUHITA, FLUTTER_MANE], 1);
        assert_eq!(ability(&s, yours(&s)[0]), Some(Ok(())));
    }

    #[test]
    fn your_active_flutter_mane_leaves_your_own_pokemon_alone() {
        let s = facing(&[FLUTTER_MANE, DRAW_2_POKEMON], 1, &[MAKUHITA], 0);
        assert_eq!(ability(&s, yours(&s)[1]), Some(Ok(())));
    }

    #[test]
    fn two_flutter_mane_facing_each_other_both_keep_midnight_fluttering() {
        // Each spares Midnight Fluttering, so neither removes the other: no cycle, and your
        // Benched Pokémon's Ability still works.
        let s = facing(&[FLUTTER_MANE, DRAW_2_POKEMON], 1, &[FLUTTER_MANE], 0);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(ability(&s, yours(&s)[1]), Some(Ok(())));
    }
}
