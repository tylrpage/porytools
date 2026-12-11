// Lillie's Pearl (JTG-151): "If the Lillie's Pokémon this card is attached to is Knocked Out by
// damage from an attack from your opponent's Pokémon, that player takes 1 fewer Prize card."
// The Prize cards owed are read at the Knock Out, as the Pokémon was, so the Pearl counts though
// it goes to the discard pile with it (M8 03, `docs/engine.md`, "Prizes owed").

card! {
    name: "Lillie's Pearl",
    print: "JTG-151",
    review: Draft,
    tool: prize_cards(-1)
        .when_holder(pokemon().of_trainer("Lillie's"))
        .if_knocked_out_by(attack_damage()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};
    use crate::game::action::{ActionKind, ConditionKind};

    const PEARL: &str = "JTG-151";
    const CLEFAIRY_EX: &str = "ASC-76"; // Lillie's Clefairy ex, 190 HP
    const RIOLU: &str = "SCR-81"; // Punch {F}{C}: 30
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const FIGHTING: &str = "MEE-14";

    /// Going second, Riolu Active with {F}{F} against their `defender` with `damage` on it, the
    /// Pearl attached to it if `pearl`, and one Benched.
    fn board(defender: &str, damage: u32, pearl: bool) -> Session<'static> {
        let s = facing_going_second(&[RIOLU, FIGHTING, FIGHTING], 0, &[defender, MAKUHITA, PEARL], 1);
        let s = with_on_active(&s, 0, &[FIGHTING, FIGHTING]);
        let s = if pearl { with_on_active(&s, 1, &[PEARL]) } else { s };
        let theirs = opponents_active(&s);
        with_damage(&s, theirs, damage)
    }

    /// The Prize cards you take from `from` on.
    fn prizes_taken(s: &Session, from: usize) -> u32 {
        s.record().nodes[from..]
            .iter()
            .find_map(|n| match n.action.kind {
                ActionKind::TakePrizes { player: 0, count } => Some(count),
                _ => None,
            })
            .expect("a Knock Out")
    }

    fn punch(s: &mut Session) -> u32 {
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        assert_checks(s);
        prizes_taken(s, at)
    }

    #[test]
    fn lillies_clefairy_ex_knocked_out_by_damage_from_your_attack_gives_up_1_fewer() {
        // 160 + Punch's 30: Knocked Out. A Pokémon ex gives up 2; the Pearl takes 1 off.
        let mut s = board(CLEFAIRY_EX, 160, true);
        let clefairy = opponents_active(&s);
        assert_eq!(punch(&mut s), 1);
        assert!(s.state().players[1].discard.contains(&clefairy));
    }

    #[test]
    fn without_the_pearl_it_gives_up_2() {
        let mut s = board(CLEFAIRY_EX, 160, false);
        assert_eq!(punch(&mut s), 2);
    }

    #[test]
    fn on_a_pokemon_that_is_not_a_lillies_pokemon_it_takes_none_off() {
        // Makuhita, 50 + 30: Knocked Out, its usual 1.
        let mut s = board(MAKUHITA, 50, true);
        assert_eq!(punch(&mut s), 1);
    }

    #[test]
    fn a_knock_out_in_pokemon_checkup_gives_up_the_usual_number() {
        // Poisoned with 180: the Checkup after your turn brings it to 190.
        let s = board(CLEFAIRY_EX, 180, true);
        let clefairy = opponents_active(&s);
        let mut s = with_conditions(&s, clefairy, &[ConditionKind::Poisoned]);
        let at = s.record().nodes.len();
        s.submit(Command::EndTurn).unwrap();
        assert_eq!(prizes_taken(&s, at), 2);
        assert!(s.state().players[1].discard.contains(&clefairy));
        assert_checks(&s);
    }

    #[test]
    fn lillies_pokemon_are_the_pokemon_named_for_lillie() {
        use crate::cards::dsl::pokemon;
        let lillies = pokemon().of_trainer("Lillie's");
        assert!(lillies.passes(cards().of_print(CLEFAIRY_EX).unwrap()));
        assert!(lillies.passes(cards().of_print("JTG-66").unwrap())); // Lillie's Cutiefly
        assert!(!lillies.passes(cards().of_print(MAKUHITA).unwrap()));
        // Lillie's Pearl is a Trainer, not a Lillie's Pokémon.
        assert!(!lillies.passes(cards().of_print(PEARL).unwrap()));
    }
}
