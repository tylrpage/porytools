// Energy Switch (MEG-115): "Move a Basic Energy from 1 of your Pokémon to another of your
// Pokémon." Moving isn't attaching: it isn't the turn's Energy attachment (rulebook, "Attach
// an Energy card": once a turn, from the hand). It would do nothing with no Basic Energy
// attached or a single Pokémon in play (the card rule on effects that would do nothing).

card! {
    name: "Energy Switch",
    print: "MEG-115",
    review: Draft,
    item: move_between_your_pokemon(basic_energy()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const ENERGY_SWITCH: &str = "MEG-115";
    const MAKUHITA: &str = "MEG-72";
    const MIST: &str = "TEF-161"; // a Special Energy
    const FIGHTING: &str = "MEE-14";

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, ENERGY_SWITCH)[0];
        s.submit(Command::PlayCard { card })
    }

    fn verdict(s: &Session) -> Result<(), Reason> {
        let card = in_hand(s, ENERGY_SWITCH)[0];
        let command = Command::PlayCard { card };
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    fn attached(s: &Session) -> Vec<Id> {
        s.state().players[0].active.as_ref().unwrap().attached.clone()
    }

    fn benched(s: &Session, i: usize) -> Id {
        s.state().players[0].bench[i].stack[0]
    }

    #[test]
    fn moves_the_basic_energy_from_the_active_to_the_benched_pokemon() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[FIGHTING], &[ENERGY_SWITCH]);
        let energy = attached(&s)[0];
        let to = benched(&s, 0);
        play(&mut s).unwrap();
        // One Basic Energy, one other Pokémon: no choice.
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(attached(&s).is_empty());
        assert_eq!(s.state().players[0].bench[0].attached, [energy]);
        assert!(last_changes(&s).contains(&ChangeKind::Move {
            cards: vec![energy],
            to: Loc {
                zone: Zone::Attached { on: to },
                player: None,
            },
        }));
        assert_checks(&s);
    }

    #[test]
    fn the_player_chooses_the_energy_then_another_of_their_pokemon() {
        let mut s = with_attached_and_hand(
            MAKUHITA,
            &[MAKUHITA, MAKUHITA],
            &[FIGHTING, FIGHTING],
            &[ENERGY_SWITCH],
        );
        let energy = attached(&s);
        let (first, second) = (benched(&s, 0), benched(&s, 1));
        play(&mut s).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Attached,
                options: energy.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(energy[1])]).unwrap();
        // The Pokémon it's attached to isn't an option.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::InPlay,
                options: vec![Pick::Card(first), Pick::Card(second)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(second)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached(&s), [energy[0]]);
        assert_eq!(s.state().players[0].bench[1].attached, [energy[1]]);
        assert!(s.state().players[0].bench[0].attached.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_energy_attached_it_cannot_be_played() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[], &[ENERGY_SWITCH]);
        assert_eq!(verdict(&s), Err(Reason::WouldHaveNoEffect));
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_in_play_it_cannot_be_played() {
        let mut s = with_attached_and_hand(MAKUHITA, &[], &[FIGHTING], &[ENERGY_SWITCH]);
        assert_eq!(verdict(&s), Err(Reason::WouldHaveNoEffect));
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn with_only_a_special_energy_attached_it_cannot_be_played() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[MIST], &[ENERGY_SWITCH]);
        assert_eq!(verdict(&s), Err(Reason::WouldHaveNoEffect));
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn a_special_energy_is_never_offered() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[MIST, FIGHTING], &[ENERGY_SWITCH]);
        let [mist, fighting] = attached(&s)[..] else {
            panic!("two Energy attached")
        };
        play(&mut s).unwrap();
        // The Basic Fighting Energy is the only option: no choice, and Mist Energy stays.
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached(&s), [mist]);
        assert_eq!(s.state().players[0].bench[0].attached, [fighting]);
        assert_checks(&s);
    }
}
