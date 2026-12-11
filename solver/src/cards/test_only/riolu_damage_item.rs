// Riolu Damage Item (TEST-47), test-only: "If you have Riolu in play, during this turn, your
// Pokémon's attacks do 30 more damage to your opponent's Active Pokémon (before applying
// Weakness and Resistance)." A "During this turn" effect under a condition: in force only when
// the condition held as the card was played, whatever the board is later (M8 12).

card! {
    name: "Riolu Damage Item",
    print: "TEST-47",
    review: Draft,
    item: when(
        in_play_named("Riolu"),
        during_this_turn(damage_done(30).to(opponents_active())),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};
    use crate::game::action::ChangeKind;

    const MAKUHITA: &str = "MEG-72"; // Corkscrew Punch {F}: 10; Weakness Psychic
    const RIOLU: &str = "SCR-81";
    const FIGHTING: &str = "MEE-14";

    /// Going second, Makuhita Active with a Fighting Energy, Riolu Benched when `benched` (else
    /// in hand), the Item in hand, against Makuhita.
    fn board(benched: bool) -> Session<'static> {
        let s = facing_going_second(
            &[MAKUHITA, RIOLU, FIGHTING, RIOLU_DAMAGE_ITEM],
            usize::from(benched),
            &[MAKUHITA],
            0,
        );
        with_on_active(&s, 0, &[FIGHTING])
    }

    fn play_item(s: &mut Session) {
        let card = in_hand(s, RIOLU_DAMAGE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    fn damage(s: &mut Session) -> u32 {
        let target = opponents_active(s);
        let changes = attack(s, 0);
        assert_checks(s);
        changes
            .iter()
            .find_map(|c| match c {
                ChangeKind::Damage { pokemon, amount } if *pokemon == target => Some(*amount),
                _ => None,
            })
            .expect("damage to their Active")
    }

    #[test]
    fn played_with_riolu_in_play_your_attack_does_30_more() {
        let mut s = board(true);
        play_item(&mut s);
        assert_eq!(damage(&mut s), 40);
    }

    #[test]
    fn played_without_riolu_it_stays_off_after_riolu_comes_into_play() {
        let mut s = board(false);
        play_item(&mut s);
        let riolu = in_hand(&s, RIOLU)[0];
        s.submit(Command::PlayBasic { card: riolu }).unwrap();
        assert_eq!(damage(&mut s), 10);
    }
}
