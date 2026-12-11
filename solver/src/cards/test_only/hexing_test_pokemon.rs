// Hexing Test Pokémon (TEST-45), test-only: a Basic Pokémon with the Ability Hex, "Once during
// your turn, you may put 3 damage counters on your opponent's Active Pokémon." Damage counters
// from an Ability: a Pokémon they bring to its HP is Knocked Out once the Ability has resolved,
// its prizes are taken and the turn goes on (`docs/engine.md`, "Knock Outs, prizes and attacks
// (M8)"). No real card file places counters from an Ability yet.

card! {
    name: "Hexing Test Pokémon",
    print: "TEST-45",
    review: Draft,
    ability: once_per_turn(damage_counters(3, on_opponents_active())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind};

    const BUDEW: &str = "ASC-16"; // 30 HP
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const MIST: &str = "TEF-161";

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    fn kinds(s: &Session, from: usize) -> Vec<ActionKind> {
        s.record().nodes[from..]
            .iter()
            .map(|n| n.action.kind.clone())
            .collect()
    }

    #[test]
    fn a_knock_out_from_its_counters_takes_its_prize_mid_turn_and_the_turn_goes_on() {
        let mut s = facing(&[HEXING_POKEMON], 0, &[BUDEW, MAKUHITA], 1);
        let (hexing, budew) = (active(&s, 0), active(&s, 1));
        let makuhita = s.state().players[1].bench[0].stack[0];
        let at = s.record().nodes.len();
        s.submit(Command::UseAbility { pokemon: hexing }).unwrap();
        assert_eq!(
            s.record().nodes[at].action.changes[0].kind,
            ChangeKind::Counters {
                pokemon: budew,
                count: 3
            }
        );
        assert_eq!(
            kinds(&s, at),
            [
                ActionKind::UseAbility {
                    player: 0,
                    pokemon: hexing
                },
                ActionKind::KnockOut { pokemon: budew },
                ActionKind::TakePrizes { player: 0, count: 1 },
                ActionKind::Promote {
                    player: 1,
                    pokemon: makuhita
                },
            ]
        );
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].prizes.len(), 5);
        assert_eq!(active(&s, 1), makuhita);
        assert_checks(&s);
    }

    #[test]
    fn a_prevention_of_effects_of_attacks_does_not_stop_an_abilitys_counters() {
        let s = facing(&[HEXING_POKEMON], 0, &[MAKUHITA, MIST], 0);
        let mut s = with_on_active(&s, 1, &[MIST]);
        let (hexing, makuhita) = (active(&s, 0), active(&s, 1));
        s.submit(Command::UseAbility { pokemon: hexing }).unwrap();
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 3);
        assert_eq!(active(&s, 1), makuhita);
        assert_checks(&s);
    }
}
