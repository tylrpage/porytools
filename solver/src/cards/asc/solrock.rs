// Solrock (ASC-106), Attack Cosmic Beam {F}, 70: "If you don't have Lunatone on your Bench,
// this attack does nothing. This attack's damage isn't affected by Weakness or Resistance."
// "Does nothing" is checked before any damage or text, and the turn still ends; the damage
// skips steps 3–4 of the damage order (`docs/engine.md`, "Knock Outs, prizes and attacks
// (M8)").

card! {
    name: "Solrock",
    print: "ASC-106",
    review: Draft,
    attack "Cosmic Beam": does_nothing_unless(in_play_named("Lunatone").on_bench())
        .not_affected_by_weakness_or_resistance(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::Session;
    use crate::game::action::{ActionKind, ChangeKind};

    const SOLROCK: &str = "MEG-75";
    const LUNATONE: &str = "MEG-74";
    const FIGHTING: &str = "MEE-14";
    const PIKACHU_EX: &str = "PRE-28"; // 190 HP, Weakness Fighting
    const MEWTWO: &str = "SCR-59"; // 130 HP, Resistance Fighting

    const COSMIC_BEAM: u8 = 0;

    /// Going second, Solrock Active with {F} attached and `bench` Benched, against `defender`.
    fn solrock_against(bench: &[&str], defender: &str) -> Session<'static> {
        let mut mine = vec![SOLROCK];
        mine.extend_from_slice(bench);
        mine.push(FIGHTING);
        let s = facing_going_second(&mine, bench.len(), &[defender], 0);
        with_on_active(&s, 0, &[FIGHTING])
    }

    /// Cosmic Beam's changes, then whether your turn ended right after it.
    fn cosmic_beam(s: &mut Session) -> (Vec<ChangeKind>, bool) {
        let at = s.record().nodes.len();
        let changes = attack(s, COSMIC_BEAM);
        assert_checks(s);
        let ended = matches!(
            s.record().nodes.get(at + 1).map(|n| &n.action.kind),
            Some(ActionKind::EndTurn { player: 0 })
        );
        (changes, ended)
    }

    fn damage(s: &Session, amount: u32) -> ChangeKind {
        ChangeKind::Damage {
            pokemon: opponents_active(s),
            amount,
        }
    }

    #[test]
    fn with_lunatone_on_the_bench_it_does_70_even_against_weakness() {
        let mut s = solrock_against(&[LUNATONE], PIKACHU_EX);
        let expected = damage(&s, 70);
        assert_eq!(cosmic_beam(&mut s), (vec![expected], true));
    }

    #[test]
    fn with_lunatone_on_the_bench_it_does_70_even_against_resistance() {
        let mut s = solrock_against(&[LUNATONE], MEWTWO);
        let expected = damage(&s, 70);
        assert_eq!(cosmic_beam(&mut s), (vec![expected], true));
    }

    #[test]
    fn with_lunatone_not_in_play_it_does_nothing_and_the_turn_ends() {
        let mut s = solrock_against(&[], PIKACHU_EX);
        assert_eq!(cosmic_beam(&mut s), (vec![], true));
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
    }

    #[test]
    fn with_only_another_pokemon_on_the_bench_it_does_nothing() {
        let mut s = solrock_against(&[SOLROCK], PIKACHU_EX);
        assert_eq!(cosmic_beam(&mut s), (vec![], true));
    }
}
