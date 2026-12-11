// Latias ex (SSP-76), Ability Skyliner: "Your Basic Pokémon in play have no Retreat Cost."
// Latias ex only needs to be in play, Active or Benched; it does nothing for an evolved Pokémon
// (owner, 2026-12-11). A Retreat Cost set to none can't be increased (TPCi Rules Team,
// 2024-11-14, https://compendium.pokegym.net/ruling/2082/): a set wins over additions
// (`docs/engine.md`, "Cost modifiers").
// Attack Eon Blade {P}{P}{C}, 200: "During your next turn, this Pokémon can't attack." A lockout
// (`docs/engine.md`, "Lockouts"): it ends when the Pokémon moves to the Bench or evolves.

card! {
    name: "Latias ex",
    print: "SSP-76",
    review: Draft,
    continuous: retreat_cost(set(&[])).to(your_pokemon().that(basic_pokemon())),
    attack "Eon Blade": this_pokemon_cant_attack_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::continuous::retreat_cost;
    use crate::engine::{Command, Locked, Outcome, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::record::Contents;

    const LATIAS_EX: &str = "SSP-76"; // Basic, Retreat Cost 2
    const MAKUHITA: &str = "MEG-72"; // Basic, Retreat Cost 2
    const RIOLU: &str = "ASC-112";
    const MEGA_LUCARIO_EX: &str = "ASC-113"; // Stage 1, Retreat Cost 2
    const PSYCHIC: &str = "MEE-5";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (LATIAS_EX.into(), 4),
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (HEAVY_TOOL.into(), 4),
            (PSYCHIC.into(), 20),
            (FIGHTING.into(), 20),
        ]
    }

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn benched(s: &Session) -> Id {
        s.state().players[0].bench[0].stack[0]
    }

    fn attach(s: &mut Session, print: &str) {
        let card = in_hand(s, print)[0];
        let onto = active(s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
    }

    fn verdict(s: &Session, command: Command) -> Result<(), Reason> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    /// Going first: `hand[0]` Active, `hand[1]` Benched, then a {F} attached to the Active on
    /// turn 1 and turn 2 (two Energy, enough for a Retreat Cost of 2).
    fn two_energy_on_the_active(hand: [&str; 7]) -> Session<'static> {
        let mut s = your_turn_1(deck(), &hand, 1, &[FIGHTING; 6], FIGHTING);
        attach(&mut s, FIGHTING);
        next_turn(&mut s, FIGHTING);
        attach(&mut s, FIGHTING);
        s
    }

    /// Retreats the Active to the first Benched Pokémon, paying with the first Energy offered
    /// if a choice comes; the cards discarded.
    fn retreat(s: &mut Session) -> Vec<Id> {
        let to = benched(s);
        s.submit(Command::Retreat { to }).unwrap();
        if let Pause::Choice(c) = s.pause() {
            let picks = c.options[..c.min as usize].to_vec();
            s.answer(&picks).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        s.state().players[0].discard.clone()
    }

    #[test]
    fn with_latias_ex_active_it_retreats_with_no_energy_discarded() {
        let hand = [LATIAS_EX, MAKUHITA, FIGHTING, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = two_energy_on_the_active(hand);
        let latias = active(&s);
        assert_eq!(retreat_cost(&s, 0), 0);
        assert!(retreat(&mut s).is_empty());
        let pk = &s.state().players[0].bench[0];
        assert_eq!(pk.stack[0], latias);
        assert_eq!(pk.attached.len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn with_latias_ex_benched_a_basic_active_retreats_with_no_energy_discarded() {
        let hand = [MAKUHITA, LATIAS_EX, FIGHTING, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = two_energy_on_the_active(hand);
        assert_eq!(retreat_cost(&s, 0), 0);
        assert!(retreat(&mut s).is_empty());
        assert_checks(&s);
    }

    #[test]
    fn an_evolved_active_still_pays_its_retreat_cost() {
        let hand = [
            RIOLU,
            LATIAS_EX,
            MEGA_LUCARIO_EX,
            FIGHTING,
            FIGHTING,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = two_energy_on_the_active(hand);
        let riolu = active(&s);
        let card = in_hand(&s, MEGA_LUCARIO_EX)[0];
        s.submit(Command::Evolve { card, onto: riolu }).unwrap();
        assert_eq!(retreat_cost(&s, 0), 2);
        assert_eq!(retreat(&mut s).len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn with_latias_ex_out_of_play_a_basic_pays_its_retreat_cost() {
        // Latias ex in the hand, not in play.
        let hand = [
            MAKUHITA, MAKUHITA, LATIAS_EX, FIGHTING, FIGHTING, PSYCHIC, PSYCHIC,
        ];
        let mut s = two_energy_on_the_active(hand);
        assert_eq!(retreat_cost(&s, 0), 2);
        assert_eq!(retreat(&mut s).len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn a_tool_that_adds_to_the_retreat_cost_doesnt_raise_no_retreat_cost() {
        // TPCi Rules Team, 2024-11-14 (compendium ruling 2082): a Retreat Cost Skyliner sets to
        // none can't be increased.
        let hand = [
            MAKUHITA, LATIAS_EX, HEAVY_TOOL, FIGHTING, FIGHTING, PSYCHIC, PSYCHIC,
        ];
        let mut s = two_energy_on_the_active(hand);
        let makuhita = active(&s);
        let card = in_hand(&s, HEAVY_TOOL)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(_) = s.pause() {
            s.answer(&[Pick::Card(makuhita)]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(retreat_cost(&s, 0), 0);
        assert!(retreat(&mut s).is_empty());
        assert_checks(&s);
    }

    /// Going first, Latias ex Active with a {P} attached each turn; on your turn 3 it uses Eon
    /// Blade. You're at your turn 4's commands.
    fn after_eon_blade() -> Session<'static> {
        let hand = [LATIAS_EX, MAKUHITA, PSYCHIC, PSYCHIC, PSYCHIC, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck(), &hand, 1, &[FIGHTING; 6], FIGHTING);
        attach(&mut s, PSYCHIC);
        next_turn(&mut s, FIGHTING);
        attach(&mut s, PSYCHIC);
        next_turn(&mut s, FIGHTING);
        attach(&mut s, PSYCHIC);
        let changes = attack(&mut s, 0);
        // 200 damage and nothing else: the lockout writes no change.
        assert_eq!(changes.len(), 1, "{changes:?}");
        s.call(Outcome::Cards(prints(&[FIGHTING]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn during_your_next_turn_eon_blade_stops_it_attacking() {
        let s = after_eon_blade();
        assert_eq!(s.lockouts(0).pokemon, [(active(&s), Locked::AnyAttack)]);
        assert_eq!(
            verdict(&s, Command::Attack { attack: 0 }),
            Err(Reason::AttackLockedOut)
        );
        assert_checks(&s);
    }

    #[test]
    fn the_turn_after_it_can_attack_again() {
        let mut s = after_eon_blade();
        next_turn(&mut s, FIGHTING);
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_eq!(verdict(&s, Command::Attack { attack: 0 }), Ok(()));
    }

    #[test]
    fn retreating_to_the_bench_ends_the_lockout() {
        let mut s = after_eon_blade();
        // No Retreat Cost (Skyliner): Latias ex goes to the Bench.
        retreat(&mut s);
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_checks(&s);
    }
}
