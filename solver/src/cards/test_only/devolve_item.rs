// Devolve Item (TEST-18), test-only: "Devolve 1 of your evolved Fighting Pokémon by putting any
// number of Evolution cards on it into your hand. (That Pokémon can't evolve this turn.)"
// Strange Timepiece's shape, for `devolve`. Devolving removes Special Conditions (owner,
// 2026-12-04).

card! {
    name: "Devolve Item",
    print: "TEST-18",
    review: Draft,
    item: devolve(pokemon().of_type(Fighting)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
    use crate::game::record::Contents;
    use crate::game::state::Conditions;

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (EVOLVE_DRAW_POKEMON.into(), 4),
            (EVOLVE_DRAW_STAGE_2.into(), 4),
            (DEVOLVE_ITEM.into(), 4),
            (FIGHTING.into(), 44),
        ]
    }

    /// Evolves your Active with `print` from your hand and uses its Ability (declined, it
    /// would be asked again when a test reopens the record).
    fn evolve(s: &mut Session, print: &str) -> Id {
        let card = in_hand(s, print)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
        s.answer(&[Pick::Card(onto)]).unwrap();
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        card
    }

    /// Your turn 3 (going first) with Makuhita, evolved into Evolve Draw Pokémon on turn 2
    /// and into Evolve Draw Stage 2 now, Active; a second Evolve Draw Pokémon in hand.
    fn stage_2_active() -> (Session<'static>, [Id; 3]) {
        let hand = [
            MAKUHITA,
            EVOLVE_DRAW_POKEMON,
            EVOLVE_DRAW_POKEMON,
            EVOLVE_DRAW_STAGE_2,
            DEVOLVE_ITEM,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let makuhita = s.state().players[0].active.as_ref().unwrap().stack[0];
        next_turn(&mut s, FIGHTING);
        let stage_1 = evolve(&mut s, EVOLVE_DRAW_POKEMON);
        next_turn(&mut s, FIGHTING);
        let stage_2 = evolve(&mut s, EVOLVE_DRAW_STAGE_2);
        (s, [makuhita, stage_1, stage_2])
    }

    #[test]
    fn devolves_to_the_chosen_card_putting_the_evolution_cards_above_it_into_the_hand() {
        let (s, [makuhita, stage_1, stage_2]) = stage_2_active();
        let mut s = with_conditions(&s, makuhita, &[ConditionKind::Poisoned, ConditionKind::Confused]);
        let card = in_hand(&s, DEVOLVE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // The only evolved Fighting Pokémon: how far it devolves, top first.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Devolve,
                options: vec![Pick::Card(stage_1), Pick::Card(makuhita)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Move {
                cards: vec![stage_2, stage_1],
                to: Loc {
                    zone: Zone::Hand,
                    player: None
                }
            }
        );
        let active = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(active.stack, vec![makuhita]);
        assert_eq!(active.conditions, Conditions::default());
        assert!(s.state().players[0].hand.contains(&stage_1));
        assert_checks(&s);
    }

    #[test]
    fn the_devolved_pokemon_cannot_evolve_this_turn_but_can_next_turn() {
        let (mut s, [makuhita, _, _]) = stage_2_active();
        let card = in_hand(&s, DEVOLVE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Card(makuhita)]).unwrap();
        let stage_1 = in_hand(&s, EVOLVE_DRAW_POKEMON)[0];
        let evolve = Command::Evolve {
            card: stage_1,
            onto: makuhita,
        };
        assert_eq!(s.submit(evolve.clone()), Err(Reason::DevolvedThisTurn));
        next_turn(&mut s, FIGHTING);
        s.submit(evolve).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn a_stage_1_devolves_to_its_basic_with_no_choice() {
        let hand = [
            MAKUHITA,
            EVOLVE_DRAW_POKEMON,
            DEVOLVE_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        next_turn(&mut s, FIGHTING);
        let stage_1 = evolve(&mut s, EVOLVE_DRAW_POKEMON);
        let card = in_hand(&s, DEVOLVE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].hand.contains(&stage_1));
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack.len(), 1);
        assert_checks(&s);
    }

    #[test]
    fn with_no_evolved_fighting_pokemon_it_cannot_be_played() {
        let hand = [
            MAKUHITA,
            DEVOLVE_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, DEVOLVE_ITEM)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
