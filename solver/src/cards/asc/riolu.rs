// Riolu (ASC-112), Accelerating Stab {F}, 30: "During your next turn, this Pokémon can't use
// Accelerating Stab." A lockout (`docs/engine.md`, "Lockouts"): it ends when the Pokémon moves
// to the Bench or evolves (rulebook: evolving or moving to the Bench ends the effects of
// attacks), and when it devolves, as devolving ends Special Conditions (owner, 2026-12-04).

card! {
    name: "Riolu",
    print: "ASC-112",
    review: Draft,
    attack "Accelerating Stab": this_pokemon_cant_use_next_turn("Accelerating Stab"),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Locked, Outcome, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::record::Contents;

    const RIOLU: &str = "ASC-112";
    const MEGA_LUCARIO_EX: &str = "ASC-113";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (DEVOLVE_ITEM.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn verdict(s: &Session, command: Command) -> Result<(), Reason> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    /// Going first, Riolu Active with {F} attached on turn 1, Mega Lucario ex and Devolve Item
    /// in hand. On your turn 2 Riolu uses Accelerating Stab; you're at your turn 3's commands.
    fn after_accelerating_stab() -> Session<'static> {
        let hand = [
            RIOLU,
            FIGHTING,
            MEGA_LUCARIO_EX,
            DEVOLVE_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, FIGHTING)[0];
        let onto = active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        next_turn(&mut s, FIGHTING);
        let changes = attack(&mut s, 0);
        // 30 damage and nothing else: the lockout writes no change.
        assert_eq!(changes.len(), 1, "{changes:?}");
        s.call(Outcome::Cards(prints(&[FIGHTING]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn during_your_next_turn_it_cant_use_accelerating_stab() {
        let s = after_accelerating_stab();
        assert_eq!(
            s.lockouts(0).pokemon,
            [(active(&s), Locked::Attack("Accelerating Stab"))]
        );
        assert_eq!(
            verdict(&s, Command::Attack { attack: 0 }),
            Err(Reason::AttackLockedOut)
        );
        assert_checks(&s);
    }

    #[test]
    fn the_turn_after_it_can_use_it_again() {
        let mut s = after_accelerating_stab();
        next_turn(&mut s, FIGHTING);
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_eq!(verdict(&s, Command::Attack { attack: 0 }), Ok(()));
    }

    #[test]
    fn evolving_ends_the_lockout_and_devolving_back_leaves_it_free() {
        let mut s = after_accelerating_stab();
        let riolu = active(&s);
        let card = in_hand(&s, MEGA_LUCARIO_EX)[0];
        s.submit(Command::Evolve { card, onto: riolu }).unwrap();
        assert!(s.lockouts(0).pokemon.is_empty());
        // Back to Riolu (Devolve Item: Mega Lucario ex into the hand): Accelerating Stab works.
        let card = in_hand(&s, DEVOLVE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(_) = s.pause() {
            s.answer(&[Pick::Card(riolu)]).unwrap();
        }
        if let Pause::Choice(c) = s.pause() {
            let picks = c.options.clone();
            s.answer(&picks).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        let top = *s.state().players[0]
            .active
            .as_ref()
            .unwrap()
            .stack
            .last()
            .unwrap();
        assert_eq!(s.state().print_of(top), Some(RIOLU));
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_eq!(verdict(&s, Command::Attack { attack: 0 }), Ok(()));
        assert_checks(&s);
    }
}
