// Ultra Ball (30C-128): "You can use this card only if you discard 2 other cards from your
// hand. Search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle
// your deck."

card! {
    name: "Ultra Ball",
    print: "30C-128",
    review: Draft,
    item: only_if(discard(Hand, 2))
        .then(search(Deck, pokemon(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChanceKind, Choice, ChoiceKind, Command, Outcome, Pause, Pick, Reason};
    use crate::game::action::{ActionKind, ChangeKind, Loc, NewCard, Seen, Zone};
    use crate::game::record::Contents;

    const ULTRA_BALL: &str = "MEG-131";
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "MEG-77";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (HARIYAMA.into(), 4),
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (FIGHTING.into(), 40),
            (ULTRA_BALL.into(), 4),
        ]
    }

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    #[test]
    fn with_only_one_other_card_in_hand_it_cannot_be_played() {
        let hand = [MAKUHITA, MAKUHITA, MAKUHITA, RIOLU, RIOLU, RIOLU, ULTRA_BALL];
        let s = your_turn_1(deck(), &hand, 5, &PRIZES, FIGHTING);
        let ball = in_hand(&s, ULTRA_BALL)[0];
        // The hand is Ultra Ball and the drawn Fighting Energy: one other card.
        assert_eq!(s.state().players[0].hand.len(), 2);
        let command = Command::PlayCard { card: ball };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::ConditionNotMet))));
        let mut s = s;
        assert_eq!(s.submit(command), Err(Reason::ConditionNotMet));
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_played() {
        // Owner ruling (2026-11-28, confirmed 2026-11-29): an empty deck is public, so a search of it
        // would do nothing. 14 cards: 7 in hand, 6 prizes and the draw for turn.
        let deck: Contents = vec![
            (MAKUHITA.into(), 1),
            (ULTRA_BALL.into(), 1),
            (FIGHTING.into(), 12),
        ];
        let hand = [
            MAKUHITA, ULTRA_BALL, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &PRIZES, FIGHTING);
        assert_eq!(s.state().players[0].deck.size(), 0);
        let ball = in_hand(&s, ULTRA_BALL)[0];
        let command = Command::PlayCard { card: ball };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::WouldHaveNoEffect))));
        assert_eq!(s.submit(command), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn discards_the_2_chosen_cards_then_reveals_the_chosen_pokemon_into_the_hand_and_shuffles() {
        let hand = [
            MAKUHITA, HARIYAMA, RIOLU, FIGHTING, FIGHTING, ULTRA_BALL, HARIYAMA,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &PRIZES, FIGHTING);
        let ball = in_hand(&s, ULTRA_BALL)[0];
        let energy = in_hand(&s, FIGHTING);
        let others: Vec<Pick> = s.state().players[0]
            .hand
            .iter()
            .filter(|&&id| id != ball)
            .map(|&id| Pick::Card(id))
            .collect();
        s.submit(Command::PlayCard { card: ball }).unwrap();

        // Any 2 of the 6 other cards.
        let Pause::Choice(discard) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(
            discard,
            Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: others,
                min: 2,
                max: 2,
            }
        );
        s.answer(&[Pick::Card(energy[0]), Pick::Card(energy[1])]).unwrap();

        // Any Pokémon left in the deck (one option per copy), or none.
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 1));
        let mut found: Vec<Pick> = search.options.clone();
        found.sort_by_key(|p| format!("{p:?}"));
        let mut expected: Vec<Pick> = [(MAKUHITA, 3), (HARIYAMA, 2), (RIOLU, 3), (MEGA_LUCARIO_EX, 4)]
            .iter()
            .flat_map(|&(p, n)| std::iter::repeat_n(Pick::Print(p.into()), n))
            .collect();
        expected.sort_by_key(|p| format!("{p:?}"));
        assert_eq!(found, expected);
        s.answer(&[Pick::Print(MEGA_LUCARIO_EX.into())]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::PlayCard {
                player: 0,
                card: ball
            }
        );
        let lucario = in_hand(&s, MEGA_LUCARIO_EX);
        assert_eq!(lucario.len(), 1);
        let to = |zone| Loc { zone, player: None };
        let changes = last_changes(&s);
        assert_eq!(
            changes[0],
            ChangeKind::Move {
                cards: vec![ball],
                to: to(Zone::Pending)
            }
        );
        assert_eq!(
            changes[1],
            ChangeKind::Move {
                cards: vec![energy[0], energy[1]],
                to: to(Zone::Discard)
            }
        );
        // You look at your deck: 31 Fighting Energy, 3 Ultra Ball and the 12 Pokémon.
        let ChangeKind::LookAtDeck {
            player: 0,
            contents: Some(seen),
        } = &changes[2]
        else {
            panic!("{:?}", changes[2]);
        };
        assert_eq!(seen.iter().map(|(_, n)| n).sum::<u32>(), 46);
        assert!(seen.contains(&(FIGHTING.into(), 31)));
        assert_eq!(
            changes[3..],
            [
                ChangeKind::FromDeck {
                    player: 0,
                    cards: vec![NewCard {
                        id: lucario[0],
                        card: Some(MEGA_LUCARIO_EX.into())
                    }],
                    to: to(Zone::Hand),
                    seen: Some(Seen::All),
                },
                ChangeKind::Shuffle { player: 0 },
                ChangeKind::Move {
                    cards: vec![ball],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_eq!(s.state().players[0].discard, vec![energy[0], energy[1], ball]);
        assert_eq!(s.state().players[0].hand.len(), 5);
        assert_checks(&s);
    }

    /// The search's options as (print, copies), sorted.
    fn offered(search: &Choice) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for pick in &search.options {
            let Pick::Print(print) = pick else {
                panic!("{pick:?}");
            };
            match counts.iter_mut().find(|(p, _)| p == print) {
                Some(entry) => entry.1 += 1,
                None => counts.push((print.clone(), 1)),
            }
        }
        counts.sort();
        counts
    }

    fn copies(list: &[(&str, usize)]) -> Vec<(String, usize)> {
        let mut list: Vec<(String, usize)> = list.iter().map(|&(p, n)| (p.to_string(), n)).collect();
        list.sort();
        list
    }

    /// Plays Ultra Ball, discarding 2 Fighting Energy.
    fn play_discarding_energy(s: &mut crate::engine::Session) {
        let ball = in_hand(s, ULTRA_BALL)[0];
        let energy = in_hand(s, FIGHTING);
        s.submit(Command::PlayCard { card: ball }).unwrap();
        s.answer(&[Pick::Card(energy[0]), Pick::Card(energy[1])]).unwrap();
    }

    const HAND: [&str; 7] = [
        MAKUHITA, HARIYAMA, RIOLU, FIGHTING, FIGHTING, ULTRA_BALL, HARIYAMA,
    ];

    // Two Mega Lucario ex prized, then a Hariyama last.
    const SOME_POKEMON_PRIZED: [&str; 6] = [
        MEGA_LUCARIO_EX,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        MEGA_LUCARIO_EX,
        HARIYAMA,
    ];

    #[test]
    fn from_a_record_with_all_six_prizes_filled_in_it_offers_exactly_the_deck_pool() {
        let s = your_turn_1(deck(), &HAND, 0, &SOME_POKEMON_PRIZED, FIGHTING);
        let mut s = as_you_saw_it(&s, 6);
        play_discarding_energy(&mut s);
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(search.kind, ChoiceKind::Search);
        // 4 of each Pokémon, less the hand's and the prized ones.
        assert_eq!(
            offered(&search),
            copies(&[(MAKUHITA, 3), (HARIYAMA, 1), (RIOLU, 3), (MEGA_LUCARIO_EX, 2)])
        );
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn with_some_prizes_unknown_explore_offers_every_unseen_copy_of_each_pokemon() {
        let s = your_turn_1(deck(), &HAND, 0, &SOME_POKEMON_PRIZED, FIGHTING);
        // The last 2 prizes (a Mega Lucario ex and a Hariyama) aren't filled in.
        let mut s = as_you_saw_it(&s, 4);
        play_discarding_energy(&mut s);
        let Pause::Chance(chance) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(chance.kind, ChanceKind::Prizes { player: 0, count: 2 });
        // Explore assumes the 2 unknown prizes aren't the cards searched for.
        s.assume().unwrap();
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(search.kind, ChoiceKind::Search);
        // 4 of each Pokémon, less the hand's and the filled-in prize.
        assert_eq!(
            offered(&search),
            copies(&[(MAKUHITA, 3), (HARIYAMA, 2), (RIOLU, 3), (MEGA_LUCARIO_EX, 3)])
        );
        s.answer(&[Pick::Print(HARIYAMA.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        // You saw your deck, but the record doesn't know all of it.
        let changes = last_changes(&s);
        assert_eq!(
            changes[2],
            ChangeKind::LookAtDeck {
                player: 0,
                contents: None
            }
        );
        assert!(!s.record().nodes.last().unwrap().called);
        assert_eq!(in_hand(&s, HARIYAMA).len(), 3);
        assert_checks(&s);
    }

    #[test]
    fn after_your_first_search_with_prizes_still_unknown_the_next_search_assumes_them_without_a_chance() {
        // Owner, 2026-11-29: once you've seen your deck, the engine itself assumes the prizes
        // not filled in aren't the cards searched for, as Explore's assume() does.
        let hand = [
            MAKUHITA, ULTRA_BALL, ULTRA_BALL, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let s = your_turn_1(deck(), &hand, 0, &SOME_POKEMON_PRIZED, FIGHTING);
        let mut s = as_you_saw_it(&s, 4);
        play_discarding_energy(&mut s);
        assert!(matches!(s.pause(), Pause::Chance(_)), "{:?}", s.pause());
        s.assume().unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));

        play_discarding_energy(&mut s);
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(search.kind, ChoiceKind::Search);
        // 4 of each Pokémon, less your Active and the filled-in prize (a Mega Lucario ex).
        assert_eq!(
            offered(&search),
            copies(&[(MAKUHITA, 3), (HARIYAMA, 4), (RIOLU, 4), (MEGA_LUCARIO_EX, 3)])
        );
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[2],
            ChangeKind::LookAtDeck {
                player: 0,
                contents: None
            }
        );
        assert!(!s.record().nodes.last().unwrap().called);
        assert_checks(&s);
    }

    #[test]
    fn before_your_first_search_it_starts_with_a_chance_over_which_unseen_cards_are_prized() {
        let s = your_turn_1(deck(), &HAND, 0, &SOME_POKEMON_PRIZED, FIGHTING);
        // No prize filled in: as you knew them before your first search.
        let mut s = as_you_saw_it(&s, 0);
        play_discarding_energy(&mut s);
        let Pause::Chance(chance) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(chance.kind, ChanceKind::Prizes { player: 0, count: 6 });
        // Your 52 unseen cards: the 60 less the 8 in your hand, in play and discarded.
        let mut pool = chance.pool.clone();
        pool.sort();
        assert_eq!(
            pool,
            copies(&[
                (MAKUHITA, 3),
                (HARIYAMA, 2),
                (RIOLU, 3),
                (MEGA_LUCARIO_EX, 4),
                (FIGHTING, 37),
                (ULTRA_BALL, 3),
            ])
            .into_iter()
            .map(|(p, n)| (p, n as u32))
            .collect::<Vec<_>>()
        );
        // Any 6 of the 52 are the prizes, each set with its hypergeometric chance:
        // all 4 Mega Lucario ex and 2 of the 37 Fighting Energy is C(37,2) / C(52,6)
        // = 666 / 20,358,520; 6 Fighting Energy is C(37,6) / C(52,6) = 2,324,784 / 20,358,520.
        let lucario_prized = Outcome::Cards(prints(&[
            MEGA_LUCARIO_EX,
            FIGHTING,
            MEGA_LUCARIO_EX,
            MEGA_LUCARIO_EX,
            FIGHTING,
            MEGA_LUCARIO_EX,
        ]));
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(close(chance.probability(&lucario_prized), 666.0 / 20_358_520.0));
        let energy = Outcome::Cards(prints(&[FIGHTING; 6]));
        assert!(close(chance.probability(&energy), 2_324_784.0 / 20_358_520.0));
        // A 5th Mega Lucario ex, or 5 prizes, aren't possible.
        let five_lucario = Outcome::Cards(prints(&[
            MEGA_LUCARIO_EX,
            MEGA_LUCARIO_EX,
            MEGA_LUCARIO_EX,
            MEGA_LUCARIO_EX,
            MEGA_LUCARIO_EX,
            FIGHTING,
        ]));
        assert_eq!(chance.probability(&five_lucario), 0.0);
        assert_eq!(s.call(five_lucario), Err(Reason::NotPossible));
        let five = Outcome::Cards(prints(&[FIGHTING; 5]));
        assert_eq!(s.call(five), Err(Reason::NotPossible));

        // Called: all 4 Mega Lucario ex are prized, so the search can't find one.
        s.call(lucario_prized).unwrap();
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(
            offered(&search),
            copies(&[(MAKUHITA, 3), (HARIYAMA, 2), (RIOLU, 3)])
        );
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
        let changes = last_changes(&s);
        let ChangeKind::LookAtDeck {
            player: 0,
            contents: Some(seen),
        } = &changes[2]
        else {
            panic!("{:?}", changes[2]);
        };
        let mut seen = seen.clone();
        seen.sort();
        let expected: Contents = copies(&[
            (MAKUHITA, 3),
            (HARIYAMA, 2),
            (RIOLU, 3),
            (FIGHTING, 35),
            (ULTRA_BALL, 3),
        ])
        .into_iter()
        .map(|(p, n)| (p, n as u32))
        .collect();
        assert_eq!(seen, expected);
        assert!(s.record().nodes.last().unwrap().called);
        assert_checks(&s);
    }
}
