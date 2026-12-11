// Unfair Stamp (TWM-165): "You can use this card only if any of your Pokémon were Knocked Out
// during your opponent's last turn. Each player shuffles their hand into their deck. Then, you
// draw 5 cards, and your opponent draws 2 cards."
// A Knock Out in Pokémon Checkup is between turns, not during your opponent's turn (Teammates:
// "Poison damage takes place in between turns", TPCi Rules Team, 2015-02-05,
// https://compendium.pokegym.net/ruling/1184/).

card! {
    name: "Unfair Stamp",
    print: "TWM-165",
    review: Draft,
    item: provided(knocked_out_during_opponents_last_turn())
        .then(shuffle_hand_into_deck().each_player())
        .then(draw(5))
        .then(opponent_draws(2)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::{ActionKind, ConditionKind};

    const STAMP: &str = "TWM-165";
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const PIKACHU_EX: &str = "PRE-28"; // Tail Whap {C}: 30
    const FIGHTING: &str = "MEE-14";

    fn active(s: &Session, player: usize) -> crate::game::Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    /// You go first with Makuhita Active (with `damage` on it, and Poisoned if `poisoned`),
    /// one Benched and Unfair Stamp in hand; their Pikachu ex has a Fighting Energy. You end your
    /// turn 1; on theirs Pikachu ex uses Tail Whap; at your turn 2's commands.
    fn after_their_attack(damage: u32, poisoned: bool) -> Session<'static> {
        let s = facing(&[MAKUHITA, MAKUHITA, STAMP], 1, &[PIKACHU_EX, FIGHTING], 0);
        let s = with_on_active(&s, 1, &[FIGHTING]);
        let yours = active(&s, 0);
        let s = with_damage(&s, yours, damage);
        let mut s = if poisoned {
            with_conditions(&s, yours, &[ConditionKind::Poisoned])
        } else {
            s
        };
        s.submit(Command::EndTurn).unwrap();
        s.roll().unwrap(); // their draw
        s.submit(Command::Attack { attack: 0 }).unwrap();
        while s.pause() != &Pause::Commands(0) {
            s.roll().unwrap(); // prizes, your draw
        }
        s
    }

    fn knocked_out(s: &Session) -> bool {
        s.record()
            .nodes
            .iter()
            .any(|n| matches!(n.action.kind, ActionKind::KnockOut { .. }))
    }

    fn cannot_be_played(mut s: Session) {
        let card = in_hand(&s, STAMP)[0];
        let command = Command::PlayCard { card };
        assert!(
            s.legal_commands()
                .contains(&(command.clone(), Err(Reason::ConditionNotMet)))
        );
        let nodes = s.record().nodes.len();
        assert_eq!(s.submit(command), Err(Reason::ConditionNotMet));
        assert_eq!(s.record().nodes.len(), nodes);
    }

    #[test]
    fn after_a_knock_out_of_yours_on_their_last_turn_each_player_shuffles_in_then_you_draw_5_and_they_draw_2()
    {
        // 60 + Tail Whap's 30: your Makuhita is Knocked Out and your Benched one promoted.
        let mut s = after_their_attack(60, false);
        assert!(knocked_out(&s));
        let card = in_hand(&s, STAMP)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        while s.pause() != &Pause::Commands(0) {
            s.roll().unwrap();
        }
        assert_eq!(s.state().players[0].hand.len(), 5);
        assert_eq!(s.state().players[1].hand.len(), 2);
        assert!(s.state().players[0].discard.contains(&card));
        assert_checks(&s);
    }

    #[test]
    fn with_no_knock_out_on_their_last_turn_it_cannot_be_played() {
        // Tail Whap's 30 leaves your Makuhita in play.
        let s = after_their_attack(0, false);
        assert!(!knocked_out(&s));
        cannot_be_played(s);
    }

    #[test]
    fn a_knock_out_in_pokemon_checkup_after_their_turn_does_not_count() {
        // 30, 40 after the Checkup after your turn, 70 after Tail Whap; 80 in the Checkup after theirs.
        let s = after_their_attack(30, true);
        assert!(knocked_out(&s));
        cannot_be_played(s);
    }
}
