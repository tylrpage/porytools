// Damage Item (TEST-6), test-only: "During this turn, your Pokémon's attacks do 30 more damage
// to your opponent's Active Pokémon (before applying Weakness and Resistance)." An Item whose
// only effect changes damage (Premium Power Pro's shape, without its type).

card! {
    name: "Damage Item",
    print: "TEST-6",
    review: Draft,
    item: more_damage_this_turn(30),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Session};
    use crate::game::action::ChangeKind;
    use crate::game::record::Contents;

    /// Psychic, Weakness Darkness, Resistance Fighting, 130 HP.
    const MEWTWO: &str = "SCR-59";
    /// Darkness; Claw Slash {D}: 20.
    const SNEASEL: &str = "PRE-61";
    /// Fighting; Beat {F}: 10.
    const MEDITITE: &str = "SCR-77";
    /// Darkness; Supersonic {D}: no damage, "Your opponent's Active Pokémon is now Confused."
    const ZUBAT: &str = "CRI-49";
    const DARKNESS: &str = "MEE-7";
    const FIGHTING: &str = "MEE-6";
    const PSYCHIC: &str = "MEE-5";

    /// Going second against Mewtwo, at your turn 1's commands with `attacker` Active and an
    /// `energy` attached, `items` Damage Items in hand.
    fn ready(attacker: &str, energy: &str, items: usize) -> Session<'static> {
        let deck: Contents = vec![
            (attacker.into(), 4),
            (energy.into(), 52),
            (DAMAGE_ITEM.into(), 4),
        ];
        let mut hand = vec![attacker, energy, energy, energy, energy, energy, energy];
        for card in hand.iter_mut().skip(2).take(items) {
            *card = DAMAGE_ITEM;
        }
        let them: Contents = vec![(MEWTWO.into(), 4), (PSYCHIC.into(), 56)];
        let mut s = against(
            1,
            Side {
                deck,
                hand: &hand,
                bench: 0,
                prizes: &[energy; 6],
                draw: energy,
            },
            Side {
                deck: them,
                hand: &[MEWTWO, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC],
                bench: 0,
                prizes: &[PSYCHIC; 6],
                draw: PSYCHIC,
            },
        );
        let card = in_hand(&s, energy)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        s
    }

    fn play_items(s: &mut Session) {
        for card in in_hand(s, DAMAGE_ITEM) {
            s.submit(Command::PlayCard { card }).unwrap();
        }
    }

    fn damage(s: &Session, amount: u32) -> ChangeKind {
        ChangeKind::Damage {
            pokemon: opponents_active(s),
            amount,
        }
    }

    #[test]
    fn the_30_is_added_before_weakness() {
        // Claw Slash 20, + 30, × 2 for Mewtwo's Darkness Weakness.
        let mut s = ready(SNEASEL, DARKNESS, 1);
        play_items(&mut s);
        assert_eq!(attack(&mut s, 0), [damage(&s, 100)]);
        assert_checks(&s);
    }

    #[test]
    fn the_30_is_added_before_resistance() {
        // Beat 10, + 30, − 30 for Mewtwo's Fighting Resistance.
        let mut s = ready(MEDITITE, FIGHTING, 1);
        play_items(&mut s);
        assert_eq!(attack(&mut s, 0), [damage(&s, 10)]);
    }

    #[test]
    fn two_played_add_60() {
        // Beat 10, + 60, − 30.
        let mut s = ready(MEDITITE, FIGHTING, 2);
        play_items(&mut s);
        assert_eq!(attack(&mut s, 0), [damage(&s, 40)]);
    }

    #[test]
    fn an_attack_that_does_no_damage_still_does_none() {
        let mut s = ready(ZUBAT, DARKNESS, 1);
        play_items(&mut s);
        let changes = attack(&mut s, 0);
        assert!(
            !changes.iter().any(|c| matches!(c, ChangeKind::Damage { .. })),
            "{changes:?}"
        );
    }

    #[test]
    fn it_lasts_only_this_turn() {
        // Played on your turn 1; on your turn 2 Claw Slash does 20 × 2 again.
        let mut s = ready(SNEASEL, DARKNESS, 1);
        play_items(&mut s);
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[PSYCHIC]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[DARKNESS]))).unwrap();
        assert_eq!(attack(&mut s, 0), [damage(&s, 40)]);
    }
}
