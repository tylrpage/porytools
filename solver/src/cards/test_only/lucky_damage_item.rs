// Lucky Damage Item (TEST-46), test-only: "Flip a coin. If heads, during this turn, your
// Pokémon's attacks do 30 more damage to your opponent's Active Pokémon (before applying
// Weakness and Resistance)." A "During this turn" effect under a coin flip: in force on heads
// only (M8 12).

card! {
    name: "Lucky Damage Item",
    print: "TEST-46",
    review: Draft,
    item: flip_a_coin().if_heads(during_this_turn(damage_done(30).to(opponents_active()))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Session};
    use crate::game::action::{ChangeKind, Coin};

    const MAKUHITA: &str = "MEG-72"; // Corkscrew Punch {F}: 10; Weakness Psychic
    const FIGHTING: &str = "MEE-14";

    /// Going second, Makuhita Active with a Fighting Energy, the Item in hand, against Makuhita.
    fn board() -> Session<'static> {
        let s = facing_going_second(&[MAKUHITA, FIGHTING, LUCKY_DAMAGE_ITEM], 0, &[MAKUHITA], 0);
        with_on_active(&s, 0, &[FIGHTING])
    }

    fn play_and_flip(s: &mut Session, coin: Coin) {
        let card = in_hand(s, LUCKY_DAMAGE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert!(matches!(s.pause(), Pause::Chance(_)));
        s.call(Outcome::Coin(coin)).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn on_heads_your_attack_does_30_more() {
        let mut s = board();
        play_and_flip(&mut s, Coin::Heads);
        let target = opponents_active(&s);
        assert_eq!(
            attack(&mut s, 0),
            [ChangeKind::Damage {
                pokemon: target,
                amount: 40
            }]
        );
        assert_checks(&s);
    }

    #[test]
    fn on_tails_your_attack_does_its_printed_damage() {
        let mut s = board();
        play_and_flip(&mut s, Coin::Tails);
        let target = opponents_active(&s);
        assert_eq!(
            attack(&mut s, 0),
            [ChangeKind::Damage {
                pokemon: target,
                amount: 10
            }]
        );
        assert_checks(&s);
    }
}
