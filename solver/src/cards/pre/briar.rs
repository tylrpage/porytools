// Briar (PRE-100): "You can use this card only if your opponent has exactly 2 Prize cards
// remaining. During this turn, if your opponent's Active Pokémon is Knocked Out by damage from an
// attack used by your Tera Pokémon, take 1 more Prize card."
// The Prize cards owed are read at the Knock Out, with the modifiers in force then (M8 03,
// `docs/engine.md`, "Prizes owed").

card! {
    name: "Briar",
    print: "PRE-100",
    review: Draft,
    supporter: provided(opponent_has_prizes(2)).then(during_this_turn(
        prize_cards(1)
            .to(opponents_active())
            .if_knocked_out_by(attack_damage().used_by(pokemon().tera()))
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

    const BRIAR: &str = "PRE-100";
    const PIKACHU_EX: &str = "PRE-28"; // Tera; Tail Whap {C}: 30
    const MAKUHITA: &str = "MEG-72"; // 80 HP; Corkscrew Punch {F}: 10
    const FIGHTING: &str = "MEE-14";

    /// Going second, `attacker` Active with a Fighting Energy and Briar in hand, against their
    /// Makuhita with 70 damage (one more hit Knocks it Out) and one Benched, with `prizes` of
    /// their Prize cards left (the rest put into their hand, a stand-in for Knock Outs).
    fn board(attacker: &str, prizes: usize) -> Session<'static> {
        let s = facing_going_second(&[attacker, FIGHTING, BRIAR], 0, &[MAKUHITA], 1);
        let s = with_on_active(&s, 0, &[FIGHTING]);
        let theirs = opponents_active(&s);
        let taken: Vec<_> = s.state().players[1].prizes[prizes..].to_vec();
        let s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: taken,
                to: Loc {
                    zone: Zone::Hand,
                    player: None,
                },
            }],
        );
        with_damage(&s, theirs, 70)
    }

    fn play_briar(s: &mut Session) {
        let card = in_hand(s, BRIAR)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    /// The Prize cards you take after the attack at `position`.
    fn prizes_taken(s: &mut Session, position: u8) -> u32 {
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: position }).unwrap();
        let taken = s.record().nodes[at..]
            .iter()
            .find_map(|n| match n.action.kind {
                ActionKind::TakePrizes { player: 0, count } => Some(count),
                _ => None,
            })
            .expect("a Knock Out");
        assert_checks(s);
        taken
    }

    #[test]
    fn it_cannot_be_played_unless_your_opponent_has_exactly_2_prize_cards_left() {
        for prizes in [3, 1] {
            let mut s = board(PIKACHU_EX, prizes);
            let card = in_hand(&s, BRIAR)[0];
            let command = Command::PlayCard { card };
            assert!(
                s.legal_commands()
                    .contains(&(command.clone(), Err(Reason::ConditionNotMet))),
                "{prizes}"
            );
            let nodes = s.record().nodes.len();
            assert_eq!(s.submit(command), Err(Reason::ConditionNotMet), "{prizes}");
            assert_eq!(s.record().nodes.len(), nodes);
        }
    }

    #[test]
    fn a_knock_out_of_their_active_by_your_tera_pokemons_attack_takes_1_more_prize_card() {
        let mut s = board(PIKACHU_EX, 2);
        play_briar(&mut s);
        // Their Makuhita gives up 1; Briar adds 1: their last 2.
        assert_eq!(prizes_taken(&mut s, 0), 2);
    }

    #[test]
    fn without_briar_the_same_knock_out_takes_1() {
        let mut s = board(PIKACHU_EX, 2);
        assert_eq!(prizes_taken(&mut s, 0), 1);
    }

    #[test]
    fn an_attack_by_a_pokemon_that_is_not_tera_takes_the_usual_1() {
        let mut s = board(MAKUHITA, 2);
        play_briar(&mut s);
        assert_eq!(prizes_taken(&mut s, 0), 1);
    }
}
