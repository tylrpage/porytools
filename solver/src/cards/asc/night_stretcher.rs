// Night Stretcher (ASC-196): "Put a Pokémon or a Basic Energy card from your discard pile into
// your hand."

card! {
    name: "Night Stretcher",
    print: "ASC-196",
    review: Draft,
    item: search(Discard, pokemon().or(basic_energy()), exactly(1), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const NIGHT_STRETCHER: &str = "SFA-61";
    const ULTRA_BALL: &str = "MEG-131";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "MEG-77";
    const FIGHTING: &str = "MEE-14";
    const MIST: &str = "TEF-161"; // Special Energy

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (ULTRA_BALL.into(), 4),
            (NIGHT_STRETCHER.into(), 4),
            (MIST.into(), 4),
            (FIGHTING.into(), 40),
        ]
    }

    const HAND: [&str; 7] = [
        RIOLU,
        ULTRA_BALL,
        NIGHT_STRETCHER,
        MEGA_LUCARIO_EX,
        FIGHTING,
        MIST,
        MIST,
    ];

    /// Your turn 1 with `discarded` (2 cards from your hand) in your discard pile, put there
    /// by Ultra Ball (which finds nothing), so the pile also holds that Ultra Ball.
    fn with_discarded(discarded: [&str; 2]) -> (Session<'static>, Vec<Id>) {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        let ball = in_hand(&s, ULTRA_BALL)[0];
        let mut cards: Vec<Id> = Vec::new();
        for print in discarded {
            let card = in_hand(&s, print)
                .into_iter()
                .find(|c| !cards.contains(c))
                .unwrap();
            cards.push(card);
        }
        s.submit(Command::PlayCard { card: ball }).unwrap();
        s.answer(&[Pick::Card(cards[0]), Pick::Card(cards[1])]).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].discard, vec![cards[0], cards[1], ball]);
        (s, cards)
    }

    fn cannot_be_played(mut s: Session) {
        let stretcher = in_hand(&s, NIGHT_STRETCHER)[0];
        let command = Command::PlayCard { card: stretcher };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::WouldHaveNoEffect))));
        let nodes = s.record().nodes.len();
        assert_eq!(s.submit(command), Err(Reason::WouldHaveNoEffect));
        assert_eq!(s.record().nodes.len(), nodes);
        assert_checks(&s);
    }

    #[test]
    fn puts_the_chosen_pokemon_or_basic_energy_from_the_discard_pile_into_the_hand() {
        let (mut s, discarded) = with_discarded([MEGA_LUCARIO_EX, FIGHTING]);
        let [lucario, energy] = discarded[..] else {
            unreachable!()
        };
        let stretcher = in_hand(&s, NIGHT_STRETCHER)[0];
        s.submit(Command::PlayCard { card: stretcher }).unwrap();

        // The Pokémon or the Basic Energy, exactly 1; not the Ultra Ball (a Trainer).
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Card(lucario), Pick::Card(energy)],
                min: 1,
                max: 1,
            })
        );
        s.answer(&[Pick::Card(lucario)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![stretcher],
                    to: to(Zone::Pending)
                },
                ChangeKind::Move {
                    cards: vec![lucario],
                    to: to(Zone::Hand)
                },
                ChangeKind::Move {
                    cards: vec![stretcher],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_eq!(in_hand(&s, MEGA_LUCARIO_EX), vec![lucario]);
        let ball = s.state().players[0].discard[1];
        assert_eq!(s.state().players[0].discard, vec![energy, ball, stretcher]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_card_it_can_take_that_card_goes_into_the_hand_with_no_choice() {
        let (mut s, discarded) = with_discarded([FIGHTING, MIST]);
        let stretcher = in_hand(&s, NIGHT_STRETCHER)[0];
        s.submit(Command::PlayCard { card: stretcher }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Move {
                cards: vec![discarded[0]],
                to: to(Zone::Hand)
            }
        );
        assert!(s.state().players[0].hand.contains(&discarded[0]));
        assert_checks(&s);
    }

    #[test]
    fn with_only_trainers_and_special_energy_in_the_discard_pile_it_cannot_be_played() {
        let (s, _) = with_discarded([MIST, MIST]);
        cannot_be_played(s);
    }

    #[test]
    fn with_an_empty_discard_pile_it_cannot_be_played() {
        let s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        assert!(s.state().players[0].discard.is_empty());
        cannot_be_played(s);
    }
}
