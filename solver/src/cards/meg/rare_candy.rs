// Rare Candy (MEG-125): "Choose 1 of your Basic Pokémon in play. If you have a Stage 2 card
// in your hand that evolves from that Pokémon, put that card onto the Basic Pokémon to evolve
// it, skipping the Stage 1. You can't use this card during your first turn or on a Basic
// Pokémon that was put into play this turn."

card! {
    name: "Rare Candy",
    print: "MEG-125",
    review: Draft,
    item: evolve_skipping_stage_1(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
    use crate::game::queries::last_evolved_turn;
    use crate::game::record::Contents;

    const RARE_CANDY: &str = "MEG-125";
    const ABRA: &str = "MEG-54";
    const KADABRA: &str = "MEG-55"; // Stage 1, evolves from Abra
    const ALAKAZAM: &str = "MEG-56"; // Stage 2, evolves from Kadabra
    const ALAKAZAM_TWM: &str = "TWM-82"; // Stage 2, evolves from Kadabra
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73"; // Stage 1, evolves from Makuhita
    const DREEPY: &str = "ASC-158";
    const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2, evolves from Drakloak (from Dreepy)
    const PSYCHIC: &str = "MEE-5";
    const FIGHTING: &str = "MEE-14";

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn deck() -> Contents {
        vec![
            (ABRA.into(), 4),
            (KADABRA.into(), 4),
            (ALAKAZAM.into(), 4),
            (ALAKAZAM_TWM.into(), 1),
            (MAKUHITA.into(), 4),
            (HARIYAMA.into(), 4),
            (DREEPY.into(), 4),
            (DRAGAPULT_EX.into(), 4),
            (PSYCHIC.into(), 10),
            (FIGHTING.into(), 13),
            (RARE_CANDY.into(), 4),
        ]
    }

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    /// Going first, at your turn 2 (the first turn you can evolve): `hand` was your opening
    /// hand, its first card your Active and the next `bench` on your Bench.
    fn your_turn_2(hand: &[&str], bench: usize) -> Session<'static> {
        let mut s = your_turn_1(deck(), hand, bench, &PRIZES, FIGHTING);
        next_turn(&mut s, FIGHTING);
        s
    }

    /// Your Pokémon in play by their bottom card: the Active, then the Bench.
    fn in_play(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
    }

    fn verdict(s: &Session, card: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, verdict)| verdict)
    }

    #[test]
    fn evolves_a_basic_straight_to_its_stage_2_and_it_keeps_its_damage_and_attachments() {
        let hand = [ABRA, PSYCHIC, RARE_CANDY, ALAKAZAM, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck(), &hand, 0, &PRIZES, FIGHTING);
        let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
        let psychic = in_hand(&s, PSYCHIC)[0];
        s.submit(Command::AttachEnergy {
            card: psychic,
            onto: abra,
        })
        .unwrap();
        next_turn(&mut s, FIGHTING);
        let s = with_damage(&s, abra, 20);
        let mut s = with_conditions(&s, abra, &[ConditionKind::Poisoned]);
        let candy = in_hand(&s, RARE_CANDY)[0];
        let alakazam = in_hand(&s, ALAKAZAM)[0];
        s.submit(Command::PlayCard { card: candy }).unwrap();

        // One Basic and one Stage 2 for it: no choice.
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![candy],
                    to: to(Zone::Pending)
                },
                ChangeKind::Move {
                    cards: vec![alakazam],
                    to: to(Zone::Stack { on: abra })
                },
                ChangeKind::Move {
                    cards: vec![candy],
                    to: to(Zone::Discard)
                },
            ]
        );
        let pk = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(pk.stack, vec![abra, alakazam]);
        assert_eq!(pk.attached, vec![psychic]);
        assert_eq!(pk.counters, 2);
        // Evolving recovers it from its Special Conditions.
        assert_eq!(pk.conditions, Default::default());
        assert_checks(&s);
    }

    #[test]
    fn the_player_chooses_which_basic_among_those_with_a_stage_2_in_hand() {
        // Abra and Dreepy have a Stage 2 in hand; Makuhita's Hariyama is a Stage 1.
        let hand = [
            ABRA,
            DREEPY,
            MAKUHITA,
            RARE_CANDY,
            ALAKAZAM,
            DRAGAPULT_EX,
            HARIYAMA,
        ];
        let mut s = your_turn_2(&hand, 2);
        let [abra, dreepy, _makuhita] = in_play(&s)[..] else {
            panic!("3 in play");
        };
        let candy = in_hand(&s, RARE_CANDY)[0];
        let dragapult = in_hand(&s, DRAGAPULT_EX)[0];
        s.submit(Command::PlayCard { card: candy }).unwrap();

        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::InPlay,
                options: vec![Pick::Card(abra), Pick::Card(dreepy)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(dreepy)]).unwrap();

        // Dreepy's only Stage 2 in hand is Dragapult ex: no second choice.
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench[0].stack, vec![dreepy, dragapult]);
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack, vec![abra]);
        assert_checks(&s);
    }

    #[test]
    fn the_player_chooses_which_stage_2_one_option_per_print() {
        let hand = [
            ABRA,
            RARE_CANDY,
            ALAKAZAM,
            ALAKAZAM,
            ALAKAZAM_TWM,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_2(&hand, 0);
        let abra = in_play(&s)[0];
        let candy = in_hand(&s, RARE_CANDY)[0];
        let alakazam = in_hand(&s, ALAKAZAM)[0];
        let alakazam_twm = in_hand(&s, ALAKAZAM_TWM)[0];
        s.submit(Command::PlayCard { card: candy }).unwrap();

        // One Basic: no choice of which. Two copies of one print are one option.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Evolution,
                options: vec![Pick::Card(alakazam), Pick::Card(alakazam_twm)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(alakazam_twm)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            s.state().players[0].active.as_ref().unwrap().stack,
            vec![abra, alakazam_twm]
        );
        assert_eq!(in_hand(&s, ALAKAZAM).len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn it_cannot_be_used_during_your_first_turn() {
        let hand = [ABRA, RARE_CANDY, ALAKAZAM, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let going_first = your_turn_1(deck(), &hand, 0, &PRIZES, FIGHTING);
        let going_second = your_turn_1_going_second(deck(), &hand, 0, &PRIZES, FIGHTING);
        for mut s in [going_first, going_second] {
            let candy = in_hand(&s, RARE_CANDY)[0];
            assert_eq!(verdict(&s, candy), Some(Err(Reason::ConditionNotMet)));
            assert_eq!(
                s.submit(Command::PlayCard { card: candy }),
                Err(Reason::ConditionNotMet)
            );
            assert_eq!(s.pause(), &Pause::Commands(0));
        }
    }

    #[test]
    fn it_cannot_be_used_on_a_basic_put_into_play_this_turn() {
        let hand = [MAKUHITA, ABRA, RARE_CANDY, ALAKAZAM, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_2(&hand, 0);
        let abra = in_hand(&s, ABRA)[0];
        s.submit(Command::PlayBasic { card: abra }).unwrap();
        let candy = in_hand(&s, RARE_CANDY)[0];
        assert_eq!(verdict(&s, candy), Some(Err(Reason::ConditionNotMet)));
        assert_eq!(
            s.submit(Command::PlayCard { card: candy }),
            Err(Reason::ConditionNotMet)
        );
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn a_basic_put_into_play_this_turn_is_not_an_option() {
        let hand = [ABRA, ABRA, RARE_CANDY, ALAKAZAM, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_2(&hand, 0);
        let old = in_play(&s)[0];
        let new = in_hand(&s, ABRA)[0];
        s.submit(Command::PlayBasic { card: new }).unwrap();
        let candy = in_hand(&s, RARE_CANDY)[0];
        let alakazam = in_hand(&s, ALAKAZAM)[0];
        s.submit(Command::PlayCard { card: candy }).unwrap();

        // Only the Abra from last turn can take it: no choice of which.
        assert_eq!(s.pause(), &Pause::Commands(0));
        let me = &s.state().players[0];
        assert_eq!(me.active.as_ref().unwrap().stack, vec![old, alakazam]);
        assert_eq!(me.bench[0].stack, vec![new]);
        assert_checks(&s);
    }

    #[test]
    fn it_cannot_be_used_without_a_stage_2_in_hand_that_evolves_from_a_basic_in_play() {
        // Kadabra and Hariyama are Stage 1s; Dragapult ex evolves from Drakloak, not from Abra
        // or Makuhita's line.
        let hand = [
            ABRA,
            MAKUHITA,
            RARE_CANDY,
            KADABRA,
            HARIYAMA,
            DRAGAPULT_EX,
            FIGHTING,
        ];
        let mut s = your_turn_2(&hand, 1);
        let candy = in_hand(&s, RARE_CANDY)[0];
        assert_eq!(verdict(&s, candy), Some(Err(Reason::ConditionNotMet)));
        assert_eq!(
            s.submit(Command::PlayCard { card: candy }),
            Err(Reason::ConditionNotMet)
        );
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn the_pokemon_counts_as_evolved_this_turn() {
        let hand = [
            ABRA, RARE_CANDY, RARE_CANDY, ALAKAZAM, ALAKAZAM, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_2(&hand, 0);
        let abra = in_play(&s)[0];
        assert_eq!(last_evolved_turn(s.state(), abra), None);
        let [first, second] = in_hand(&s, RARE_CANDY)[..] else {
            panic!("2 in hand");
        };
        s.submit(Command::PlayCard { card: first }).unwrap();

        assert_eq!(last_evolved_turn(s.state(), abra), Some(s.state().turn));
        // It's no longer a Basic, so the second Rare Candy has nothing to evolve.
        assert_eq!(verdict(&s, second), Some(Err(Reason::ConditionNotMet)));
        assert_checks(&s);
    }
}
