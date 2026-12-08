// Clinging Test Pokémon (TEST-27), test-only. Clinging Bite {}: "During your opponent's next
// turn, the Defending Pokémon can't retreat."; Glare {}: "During your opponent's next turn,
// the Defending Pokémon can't attack."; Item Jam {}: "During your opponent's next turn, they
// can't play any Item cards from their hand." The opponent's lockouts (`docs/engine.md`,
// "Lockouts"); on a Pokémon they end when it moves to the Bench, evolves or devolves.

card! {
    name: "Clinging Test Pokémon",
    print: "TEST-27",
    review: Draft,
    attack "Clinging Bite": defending_cant_retreat_next_turn(),
    attack "Glare": defending_cant_attack_next_turn(),
    attack "Item Jam": opponent_cant_play_items_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Locked, Outcome, Pause, Reason, Session};
    use crate::game::Id;

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const SWITCH: &str = "MEG-130";
    const AIR_BALLOON: &str = "ASC-181";

    /// Going first, Makuhita Active (with {F} attached) and Makuhita on the Bench, Switch and
    /// Air Balloon in hand, facing Clinging Test Pokémon. Your turn 1 ends; on their turn 1
    /// it uses the attack at `position`; you're at your turn 2's commands.
    fn after_their_attack(position: u8) -> Session<'static> {
        let mut s = facing(
            &[MAKUHITA, MAKUHITA, FIGHTING, SWITCH, AIR_BALLOON],
            1,
            &[CLINGING_POKEMON],
            0,
        );
        let card = in_hand(&s, FIGHTING)[0];
        let onto = your_active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        s.submit(Command::Attack { attack: position }).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    fn your_active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn your_benched(s: &Session) -> Id {
        s.state().players[0].bench[0].stack[0]
    }

    /// The verdict `legal_commands` gives the command.
    fn verdict(s: &Session, command: Command) -> Result<(), Reason> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    fn play(s: &mut Session, print: &str) -> Result<(), Reason> {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card })
    }

    #[test]
    fn after_clinging_bite_the_defending_pokemon_cant_retreat_but_switch_works() {
        let mut s = after_their_attack(0);
        let defending = your_active(&s);
        assert_eq!(s.lockouts(0).pokemon, [(defending, Locked::Retreat)]);
        let to = your_benched(&s);
        assert_eq!(s.submit(Command::Retreat { to }), Err(Reason::RetreatLockedOut));
        assert_eq!(
            verdict(&s, Command::Retreat { to }),
            Err(Reason::RetreatLockedOut)
        );
        // It can still attack, and Switch is legal: switching by an effect isn't retreating.
        assert_eq!(verdict(&s, Command::Attack { attack: 0 }), Ok(()));
        play(&mut s, SWITCH).unwrap();
        // On the Bench, the lockout is over: back in the Active Spot it isn't the Defending
        // Pokémon any more.
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn after_glare_the_defending_pokemon_cant_attack() {
        let s = after_their_attack(1);
        let defending = your_active(&s);
        assert_eq!(s.lockouts(0).pokemon, [(defending, Locked::AnyAttack)]);
        assert_eq!(
            verdict(&s, Command::Attack { attack: 0 }),
            Err(Reason::AttackLockedOut)
        );
        // Retreating isn't locked (its cost of 2 isn't met: 1 Energy attached).
        let to = your_benched(&s);
        assert_eq!(
            verdict(&s, Command::Retreat { to }),
            Err(Reason::RetreatCostNotMet)
        );
    }

    #[test]
    fn after_item_jam_you_cant_play_items_but_tools_are_not_items() {
        let mut s = after_their_attack(2);
        assert!(s.lockouts(0).items);
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_eq!(play(&mut s, SWITCH), Err(Reason::ItemsLockedOut));
        assert_eq!(verdict(&s, Command::Attack { attack: 0 }), Ok(()));
        // Air Balloon is a Pokémon Tool.
        let card = in_hand(&s, AIR_BALLOON)[0];
        assert_eq!(verdict(&s, Command::PlayCard { card }), Ok(()));
    }

    #[test]
    fn the_lockout_lasts_only_your_next_turn() {
        let mut s = after_their_attack(0);
        // Your turn ends; their next turn passes with no attack; at your following turn the
        // lockout is over.
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.lockouts(0), Default::default());
        let to = your_benched(&s);
        assert_eq!(
            verdict(&s, Command::Retreat { to }),
            Err(Reason::RetreatCostNotMet)
        );
    }
}
