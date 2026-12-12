// Surfing Beach (MEG-129): "Once during each player's turn, that player may switch their Active
// Water Pokémon with 1 of their Benched Water Pokémon."
// Using a Stadium is not an Ability, and its switch is not the turn's retreat (rulebook: only
// the retreat is retreating). The compendium has no ruling on the card (searched 2026-12-11).

card! {
    name: "Surfing Beach",
    print: "MEG-129",
    review: Draft,
    stadium: [],
    once_during_each_players_turn: switch_active()
        .of(pokemon().of_type(Water))
        .of_active(pokemon().of_type(Water)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::{ActionKind, ChangeKind};
    use crate::game::queries::retreated_this_turn;
    use crate::game::record::Contents;

    const SURFING_BEACH: &str = "MEG-129";
    const SNOVER: &str = "MEG-35"; // Water
    const MARILL: &str = "SCR-33"; // Water
    const CLAUNCHER: &str = "MEG-37"; // Water
    const MAKUHITA: &str = "MEG-72"; // Fighting

    /// Going first: `active` Active, `bench` on the Bench, Surfing Beach played from the hand.
    fn board(active: &str, bench: &[&str]) -> Session<'static> {
        let deck: Contents = vec![
            (SURFING_BEACH.into(), 1),
            (SNOVER.into(), 2),
            (MARILL.into(), 1),
            (CLAUNCHER.into(), 1),
            (MAKUHITA.into(), 55),
        ];
        let mut hand = vec![active];
        hand.extend_from_slice(bench);
        hand.push(SURFING_BEACH);
        while hand.len() < 7 {
            hand.push(MAKUHITA);
        }
        let mut s = your_turn_1(deck, &hand, bench.len(), &[MAKUHITA; 6], MAKUHITA);
        let card = in_hand(&s, SURFING_BEACH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    fn verdict(s: &Session) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseStadium)
            .map(|(_, v)| v)
    }

    fn active_top(s: &Session) -> Option<String> {
        let pk = s.state().players[0].active.as_ref()?;
        s.state().print_of(*pk.stack.last()?).map(String::from)
    }

    #[test]
    fn it_switches_the_active_water_pokemon_with_a_benched_water_pokemon_of_the_players_choice() {
        let mut s = board(SNOVER, &[MAKUHITA, MARILL, CLAUNCHER]);
        assert_eq!(verdict(&s), Some(Ok(())));
        s.submit(Command::UseStadium).unwrap();
        // Only the Benched Water Pokémon are options.
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        let bench = &s.state().players[0].bench;
        assert_eq!(
            choice.options,
            vec![
                crate::engine::Pick::Card(bench[1].stack[0]),
                crate::engine::Pick::Card(bench[2].stack[0])
            ]
        );
        assert_eq!((choice.min, choice.max), (1, 1));
        s.answer(&[choice.options[0].clone()]).unwrap();
        assert_eq!(active_top(&s), Some(MARILL.into()));
        let node = s.record().main_line_end().unwrap();
        let action = &s.record().nodes[node].action;
        assert!(matches!(action.kind, ActionKind::UseStadium { player: 0, .. }));
        assert!(matches!(
            action.changes.iter().map(|c| &c.kind).collect::<Vec<_>>()[..],
            [ChangeKind::Switch { player: 0, .. }]
        ));
        // Not the turn's retreat.
        assert!(!retreated_this_turn(s.state(), 0));
        assert_checks(&s);
    }

    #[test]
    fn with_one_benched_water_pokemon_it_switches_with_no_choice() {
        let mut s = board(SNOVER, &[MAKUHITA, MARILL]);
        s.submit(Command::UseStadium).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(active_top(&s), Some(MARILL.into()));
        assert_checks(&s);
    }

    #[test]
    fn with_an_active_that_isnt_water_it_would_do_nothing() {
        let s = board(MAKUHITA, &[MARILL]);
        assert_eq!(verdict(&s), Some(Err(Reason::WouldHaveNoEffect)));
        assert_eq!(
            s.clone().submit(Command::UseStadium),
            Err(Reason::WouldHaveNoEffect)
        );
    }

    #[test]
    fn with_no_benched_water_pokemon_it_would_do_nothing() {
        let s = board(SNOVER, &[MAKUHITA]);
        assert_eq!(verdict(&s), Some(Err(Reason::WouldHaveNoEffect)));
    }

    #[test]
    fn it_is_used_once_during_each_players_turn() {
        let mut s = board(SNOVER, &[MARILL]);
        s.submit(Command::UseStadium).unwrap();
        // Marill is Water too: only the limit stops it.
        assert_eq!(verdict(&s), Some(Err(Reason::StadiumAlreadyUsed)));
        assert_eq!(
            s.clone().submit(Command::UseStadium),
            Err(Reason::StadiumAlreadyUsed)
        );
        next_turn(&mut s, MAKUHITA);
        assert_eq!(verdict(&s), Some(Ok(())));
        s.submit(Command::UseStadium).unwrap();
        assert_eq!(active_top(&s), Some(SNOVER.into()));
        assert_checks(&s);
    }

    #[test]
    fn with_no_stadium_in_play_it_isnt_offered() {
        let deck: Contents = vec![(SNOVER.into(), 2), (MARILL.into(), 1), (MAKUHITA.into(), 57)];
        let hand = [SNOVER, MARILL, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA];
        let s = your_turn_1(deck, &hand, 1, &[MAKUHITA; 6], MAKUHITA);
        assert_eq!(verdict(&s), None);
        assert_eq!(s.clone().submit(Command::UseStadium), Err(Reason::NoStadium));
    }
}
