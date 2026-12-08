// Dudunsparce (PRE-80), Ability Run Away Draw: "Once during your turn, you may draw 3 cards.
// If you drew any cards in this way, shuffle this Pokémon and all attached cards into your
// deck."
// Owner, 2026-11-29: it can't be used with an empty deck (the draw would do nothing). The Active
// can use it with an empty Bench: its player then has no Pokémon in play and loses.

card! {
    name: "Dudunsparce",
    print: "PRE-80",
    review: Draft,
    ability: once_per_turn(draw(3).then(when(drew_any(), shuffle_this_pokemon_into_deck()))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{
        Chance, ChanceKind, Choice, ChoiceKind, Command, Outcome, Pause, Pick, Reason, Session,
    };
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, DeckPos, EndReason, Loc, Zone};
    use crate::game::record::Contents;

    const DUNSPARCE: &str = "PRE-79";
    const DUDUNSPARCE: &str = "PRE-80";
    const PSYCHIC: &str = "MEE-5";

    const PRIZES: [&str; 6] = [PSYCHIC; 6];

    fn deck() -> Contents {
        vec![
            (DUNSPARCE.into(), 4),
            (DUDUNSPARCE.into(), 4),
            (PSYCHIC.into(), 52),
        ]
    }

    /// Your Pokémon in play by their bottom card: the Active, then the Bench.
    fn in_play(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
    }

    /// Going first, at your turn 2 with `hand` as your opening hand (its first card Active,
    /// the next `bench` on the Bench), after evolving each Dunsparce in play with a Dudunsparce
    /// from the hand, in order.
    fn your_turn_2_evolved(hand: &[&str], bench: usize) -> Session<'static> {
        let mut s = your_turn_1(deck(), hand, bench, &PRIZES, PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        for onto in in_play(&s) {
            let Some(&card) = in_hand(&s, DUDUNSPARCE).first() else {
                break;
            };
            if s.state().print_of(onto) == Some(DUNSPARCE) {
                s.submit(Command::Evolve { card, onto }).unwrap();
            }
        }
        s
    }

    fn draw_count(s: &Session) -> u32 {
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count },
            ..
        }) = s.pause()
        else {
            panic!("{:?}", s.pause());
        };
        *count
    }

    #[test]
    fn draws_3_then_shuffles_it_its_lower_stage_and_its_attached_cards_into_the_deck() {
        let hand = [
            DUNSPARCE,
            DUNSPARCE,
            DUDUNSPARCE,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, PSYCHIC);
        let benched = in_play(&s)[1];
        let energy = in_hand(&s, PSYCHIC)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: benched,
        })
        .unwrap();
        next_turn(&mut s, PSYCHIC);
        let dudunsparce = in_hand(&s, DUDUNSPARCE)[0];
        s.submit(Command::Evolve {
            card: dudunsparce,
            onto: benched,
        })
        .unwrap();
        let deck_before = s.state().players[0].deck.size();

        s.submit(Command::UseAbility { pokemon: dudunsparce }).unwrap();
        assert_eq!(draw_count(&s), 3);
        s.call(Outcome::Cards(prints(&[DUNSPARCE, PSYCHIC, DUDUNSPARCE])))
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: benched
            }
        );
        let changes = last_changes(&s);
        assert!(matches!(&changes[0], ChangeKind::Draw { player: 0, cards } if cards.len() == 3));
        assert_eq!(
            changes[1..],
            [
                ChangeKind::ToDeck {
                    cards: vec![benched, dudunsparce, energy],
                    pos: DeckPos::Pool
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert_eq!(in_play(&s).len(), 1);
        assert_eq!(s.state().players[0].deck.size(), deck_before - 3 + 3);
        assert_checks(&s);
    }

    const HAND: [&str; 7] = [
        DUNSPARCE,
        DUNSPARCE,
        DUNSPARCE,
        DUDUNSPARCE,
        DUDUNSPARCE,
        PSYCHIC,
        PSYCHIC,
    ];

    fn use_and_draw(s: &mut Session, pokemon: Id) {
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s.call(Outcome::Cards(prints(&[PSYCHIC; 3]))).unwrap();
    }

    #[test]
    fn used_by_the_active_the_player_chooses_a_benched_pokemon_to_promote() {
        let mut s = your_turn_2_evolved(&HAND[..], 2);
        let [active, bench_1, bench_2] = in_play(&s)[..] else {
            panic!()
        };
        use_and_draw(&mut s, active);

        assert_eq!(s.state().players[0].active, None);
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Promote,
                options: vec![Pick::Card(bench_1), Pick::Card(bench_2)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(bench_2)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::Promote {
                player: 0,
                pokemon: bench_2
            }
        );
        assert_eq!(
            last_changes(&s),
            [ChangeKind::Move {
                cards: vec![bench_2],
                to: Loc {
                    zone: Zone::Active,
                    player: None
                }
            }]
        );
        assert_checks(&s);
    }

    #[test]
    fn used_by_the_active_with_one_benched_pokemon_that_one_is_promoted() {
        let mut s = your_turn_2_evolved(&HAND[..], 1);
        let [active, benched] = in_play(&s)[..] else {
            panic!()
        };
        use_and_draw(&mut s, active);

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_play(&s), vec![benched]);
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::Promote {
                player: 0,
                pokemon: benched
            }
        );
        assert_checks(&s);
    }

    fn verdict(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, verdict)| verdict)
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_used() {
        // 15 cards: 7 in hand, 6 prized, and the draws for your turns 1 and 2.
        let deck = vec![
            (DUNSPARCE.into(), 4),
            (DUDUNSPARCE.into(), 4),
            (PSYCHIC.into(), 7),
        ];
        let hand = [
            DUNSPARCE,
            DUNSPARCE,
            DUDUNSPARCE,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let prizes = [PSYCHIC, PSYCHIC, PSYCHIC, DUNSPARCE, DUNSPARCE, DUDUNSPARCE];
        let mut s = your_turn_1(deck, &hand, 1, &prizes, DUDUNSPARCE);
        next_turn(&mut s, DUDUNSPARCE);
        let active = in_play(&s)[0];
        let card = in_hand(&s, DUDUNSPARCE)[0];
        s.submit(Command::Evolve { card, onto: active }).unwrap();
        assert_eq!(s.state().players[0].deck.size(), 0);
        let nodes = s.record().nodes.len();

        // Both players see the deck is empty: the Ability would do nothing.
        assert_eq!(verdict(&s, active), Some(Err(Reason::WouldHaveNoEffect)));
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: active }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_eq!(s.record().nodes.len(), nodes);
        assert_eq!(
            s.state().players[0].active.as_ref().unwrap().stack,
            vec![active, card]
        );
    }

    #[test]
    fn two_dudunsparce_can_each_use_it_once_in_a_turn() {
        let mut s = your_turn_2_evolved(&HAND[..], 2);
        let [first, second, third] = in_play(&s)[..] else {
            panic!()
        };
        assert_eq!(verdict(&s, first), Some(Ok(())));
        assert_eq!(verdict(&s, second), Some(Ok(())));
        use_and_draw(&mut s, second);

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(verdict(&s, first), Some(Ok(())));
        // The one that used it is back in the deck.
        assert_eq!(verdict(&s, second), None);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: second }),
            Err(Reason::NotInPlay)
        );
        use_and_draw(&mut s, first);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_play(&s), vec![third]);
        assert_checks(&s);
    }

    #[test]
    fn a_dudunsparce_that_used_it_this_turn_cannot_use_it_again_until_your_next_turn() {
        let s = your_turn_2_evolved(&HAND[..], 2);
        let [first, second, _] = in_play(&s)[..] else {
            panic!()
        };
        // A record where it used Run Away Draw and stayed in play (written by hand).
        let mut s = with_action(
            &s,
            ActionKind::UseAbility {
                player: 0,
                pokemon: first,
            },
        );

        assert_eq!(verdict(&s, first), Some(Err(Reason::AbilityAlreadyUsed)));
        assert_eq!(verdict(&s, second), Some(Ok(())));
        next_turn(&mut s, PSYCHIC);
        assert_eq!(verdict(&s, first), Some(Ok(())));
    }

    #[test]
    fn a_pokemon_without_an_ability_offers_none() {
        let s = your_turn_2_evolved(&HAND[..], 2);
        let unevolved = in_play(&s)[2];
        assert_eq!(verdict(&s, unevolved), None);
        let mut s = s;
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: unevolved }),
            Err(Reason::NoAbility)
        );
    }

    #[test]
    fn used_by_the_active_with_an_empty_bench_you_have_no_pokemon_left_and_lose() {
        let mut s = your_turn_2_evolved(&HAND[..], 0);
        let active = in_play(&s)[0];
        use_and_draw(&mut s, active);

        assert_eq!(s.pause(), &Pause::Ended);
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::EndGame {
                winner: Some(1),
                reason: EndReason::NoPokemon
            }
        );
        assert_checks(&s);
    }
}
