// Bench Draw Supporter (TEST-15), test-only: "Draw a card for each of your opponent's Benched
// Pokémon." Morty's Conviction's draw, for `draw(1).for_each(opponents_benched_pokemon())`.

card! {
    name: "Bench Draw Supporter",
    print: "TEST-15",
    review: Draft,
    supporter: draw(1).for_each(opponents_benched_pokemon()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause, Reason, Session};
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (BENCH_DRAW_SUPPORTER.into(), 4),
            (FIGHTING.into(), 52),
        ]
    }

    /// Your turn 1 going second, against an opponent with `bench` Benched Makuhita.
    fn against_a_bench_of(bench: usize) -> Session<'static> {
        let you = [
            MAKUHITA,
            BENCH_DRAW_SUPPORTER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let them = [
            MAKUHITA, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        against(
            1,
            Side {
                deck: deck(),
                hand: &you,
                bench: 0,
                prizes: &[FIGHTING; 6],
                draw: FIGHTING,
            },
            Side {
                deck: deck(),
                hand: &them,
                bench,
                prizes: &[FIGHTING; 6],
                draw: FIGHTING,
            },
        )
    }

    #[test]
    fn draws_a_card_for_each_of_the_opponents_benched_pokemon() {
        let mut s = against_a_bench_of(2);
        let card = in_hand(&s, BENCH_DRAW_SUPPORTER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert!(
            matches!(
                s.pause(),
                Pause::Chance(Chance {
                    kind: ChanceKind::Cards { player: 0, count: 2 },
                    ..
                })
            ),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn with_no_opponents_benched_pokemon_it_cannot_be_played() {
        let mut s = against_a_bench_of(0);
        let card = in_hand(&s, BENCH_DRAW_SUPPORTER)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
