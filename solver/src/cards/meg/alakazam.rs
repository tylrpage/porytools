// Alakazam (MEG-56), Ability Psychic Draw: "Once during your turn, when you play this Pokémon
// from your hand to evolve 1 of your Pokémon, you may use this Ability. Draw 3 cards."
// Attack Powerful Hand {P}: "Place 2 damage counters on your opponent's Active Pokémon for each
// card in your hand." The hand is counted as the attack runs. Damage counters placed by an
// effect skip the damage order (no Weakness); "prevent all effects of attacks" on the target
// stops them (`docs/engine.md`, "Knock Outs, prizes and attacks (M8)").
// Owner, 2026-12-04 (Kadabra): Psychic Draw also fires when a card effect puts it from the hand
// onto a Pokémon (Rare Candy).

card! {
    name: "Alakazam",
    print: "MEG-56",
    review: Draft,
    ability: once_per_turn(draw(3)).when_played_from_hand_to_evolve().may(),
    attack "Powerful Hand": damage_counters_for_each(2, cards_in_your_hand(), on_opponents_active()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind};

    const ABRA: &str = "MEG-54";
    const KADABRA: &str = "MEG-55";
    const ALAKAZAM: &str = "MEG-56";
    const PSYCHIC: &str = "MEE-5";
    const MAKUHITA: &str = "MEG-72"; // 80 HP, Weakness Psychic
    const KANGASKHAN: &str = "MEG-104"; // Mega Kangaskhan ex, 300 HP
    const MIST: &str = "TEF-161";

    const POWERFUL_HAND: u8 = 0;

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    /// Going second, your Abra evolved into Kadabra and then Alakazam with {P} attached (by
    /// hand), against `theirs` Active (with `extra` in their hand): 4 cards left in your hand.
    fn ready(theirs: &'static str, extra: &[&'static str]) -> Session<'static> {
        let mut them = vec![theirs];
        them.extend_from_slice(extra);
        let s = facing_going_second(&[ABRA, KADABRA, ALAKAZAM, PSYCHIC], 0, &them, 0);
        let s = with_on_active(&s, 0, &[KADABRA, ALAKAZAM, PSYCHIC]);
        assert_eq!(s.state().players[0].hand.len(), 4);
        s
    }

    fn counters(pokemon: Id, count: u32) -> ChangeKind {
        ChangeKind::Counters { pokemon, count }
    }

    #[test]
    fn powerful_hand_places_2_counters_for_each_card_in_your_hand() {
        let mut s = ready(KANGASKHAN, &[]);
        let target = active(&s, 1);
        assert_eq!(attack(&mut s, POWERFUL_HAND), [counters(target, 8)]);
        assert_checks(&s);
    }

    #[test]
    fn the_hand_is_counted_as_the_attack_runs() {
        let s = ready(KANGASKHAN, &[]);
        let target = active(&s, 1);
        let hand: Vec<Id> = s.state().players[0].hand[..3].to_vec();
        let mut s = with_in_discard(&s, &hand);
        assert_eq!(attack(&mut s, POWERFUL_HAND), [counters(target, 2)]);
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_hand_it_places_no_counters() {
        let s = ready(KANGASKHAN, &[]);
        let hand: Vec<Id> = s.state().players[0].hand.clone();
        let mut s = with_in_discard(&s, &hand);
        assert_eq!(attack(&mut s, POWERFUL_HAND), []);
        assert_checks(&s);
    }

    #[test]
    fn weakness_does_not_change_the_counters_and_8_knock_out_an_80_hp_makuhita() {
        // Makuhita is weak to Psychic: damage would double, counters don't.
        let mut s = ready(MAKUHITA, &[]);
        let makuhita = active(&s, 1);
        let at = s.record().nodes.len();
        assert_eq!(attack(&mut s, POWERFUL_HAND), [counters(makuhita, 8)]);
        assert_eq!(
            s.record().nodes[at + 1].action.kind,
            ActionKind::KnockOut { pokemon: makuhita }
        );
        assert_checks(&s);
    }

    #[test]
    fn mist_energy_on_their_active_stops_the_counters() {
        let s = ready(KANGASKHAN, &[MIST]);
        let mut s = with_on_active(&s, 1, &[MIST]);
        assert_eq!(attack(&mut s, POWERFUL_HAND), []);
        assert_checks(&s);
    }

    #[test]
    fn evolving_from_the_hand_offers_psychic_draw_and_it_draws_3() {
        // Your turn 2 going first: Abra Active with Kadabra on it since turn 1 (by hand), Alakazam
        // in hand.
        let deck = vec![
            (ABRA.into(), 4),
            (KADABRA.into(), 4),
            (ALAKAZAM.into(), 4),
            (PSYCHIC.into(), 48),
        ];
        let hand = [ABRA, KADABRA, ALAKAZAM, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let mut s = with_on_active(&s, 0, &[KADABRA]);
        next_turn(&mut s, PSYCHIC);
        let abra = active(&s, 0);
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, ALAKAZAM)[0];
        s.submit(Command::Evolve { card, onto: abra }).unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::May);
        s.answer(&[Pick::Card(abra)]).unwrap();
        assert!(
            matches!(
                s.pause(),
                Pause::Chance(Chance {
                    kind: ChanceKind::Cards { player: 0, count: 3 },
                    ..
                })
            ),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1 + 3);
        assert_checks(&s);
    }
}
