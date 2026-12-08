// Growing Grass Energy (POR-86): "As long as this card is attached to a Pokémon, it provides
// {G} Energy. The {G} Pokémon this card is attached to gets +20 HP." The +20 HP is declared
// (a continuous effect on the holder, while it's a Grass Pokémon) and applied in M8; until
// then Checkup Knock Outs read printed HP.

card! {
    name: "Growing Grass Energy",
    print: "POR-86",
    review: Draft,
    energy: provides(Grass),
    continuous: hp(20).when_holder(pokemon().of_type(Grass)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};

    const GROWING_GRASS: &str = "POR-86";
    const MIST: &str = "TEF-161";
    const TANGELA: &str = "TWM-1"; // Vine Slap {G}{C}

    fn vine_slap(s: &crate::engine::Session) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack: 1 })
            .map(|(_, v)| v)
    }

    #[test]
    fn it_declares_20_more_hp_for_the_grass_pokemon_it_is_attached_to() {
        use crate::cards::dsl::{Grass, pokemon};
        use crate::engine::continuous::Source;
        use crate::engine::{Amount, ContinuousEffect, ContinuousKind, ModifierKind, Role, Target};
        assert_eq!(
            super::def().continuous,
            vec![ContinuousEffect {
                source: Source::Attached,
                target: Target {
                    role: Role::Holder,
                    filter: None,
                    is: None,
                },
                condition: Some(pokemon().of_type(Grass)),
                holder_is: None,
                kind: ContinuousKind::Modifier(ModifierKind::Hp(Amount::By(20))),
            }]
        );
    }

    #[test]
    fn it_pays_a_grass_symbol() {
        let mut s = with_attached(TANGELA, &[], &[GROWING_GRASS, MIST]);
        assert_eq!(vine_slap(&s), Some(Ok(())));
        attack(&mut s, 1);
        assert_checks(&s);
    }

    #[test]
    fn without_it_the_grass_symbol_is_unpaid() {
        let s = with_attached(TANGELA, &[], &[MIST, MIST]);
        assert_eq!(vine_slap(&s), Some(Err(Reason::AttackCostNotMet)));
    }
}
