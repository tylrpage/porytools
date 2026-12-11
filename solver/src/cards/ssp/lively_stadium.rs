// Lively Stadium (SSP-180): "Each Basic Pokémon in play (both yours and your opponent's) gets
// +30 HP." An HP modifier on each Pokémon in play whose top card is a Basic Pokémon: Knock
// Outs read HP after it, after an action and at Checkup (`docs/engine.md`, "Knock Outs, prizes
// and attacks (M8)"). When the Stadium leaves play, a Pokémon whose damage now reaches its HP
// is Knocked Out (TPCi Rules Team, Surging Sparks FAQ, 2024-11-07,
// https://compendium.pokegym.net/ruling/2041/).

card! {
    name: "Lively Stadium",
    print: "SSP-180",
    review: Draft,
    stadium: hp(30).to(each_pokemon_in_play().that(basic_pokemon())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::cards::{Review, Status, status};
    use crate::engine::continuous::hp;
    use crate::engine::{Command, Session};
    use crate::game::Id;
    use crate::game::action::ActionKind;

    const LIVELY: &str = "SSP-180";
    const MAKUHITA: &str = "MEG-72"; // Basic, 80 HP
    const HARIYAMA: &str = "MEG-73"; // Stage 1, 150 HP

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    fn knocked_out(s: &Session) -> bool {
        s.record()
            .nodes
            .iter()
            .any(|n| matches!(n.action.kind, ActionKind::KnockOut { .. }))
    }

    fn play(s: &mut Session, print: &str) {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    #[test]
    fn each_basic_pokemon_in_play_on_both_sides_gets_30_more_hp_and_no_evolved_one() {
        let s = facing(&[MAKUHITA, MAKUHITA, LIVELY, HARIYAMA], 1, &[MAKUHITA], 0);
        let mut s = with_on_active(&s, 0, &[HARIYAMA]);
        let (hariyama, benched, theirs) = (
            active(&s, 0),
            s.state().players[0].bench[0].stack[0],
            active(&s, 1),
        );
        play(&mut s, LIVELY);
        assert_eq!(hp(&s, benched), Some(110));
        assert_eq!(hp(&s, theirs), Some(110));
        assert_eq!(hp(&s, hariyama), Some(150));
        assert_checks(&s);
    }

    #[test]
    fn with_it_makuhita_holds_100_damage_and_is_knocked_out_once_it_is_replaced() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[], &[LIVELY, PLAIN_STADIUM]);
        let makuhita = active(&s, 0);
        play(&mut s, LIVELY);
        let mut s = with_damage(&s, makuhita, 100);
        // Complete actions and the Checkups read 110 HP.
        next_turn(&mut s, MAKUHITA);
        assert!(!knocked_out(&s));
        assert_eq!(active(&s, 0), makuhita);
        // Another Stadium discards it: back to 80 HP.
        play(&mut s, PLAIN_STADIUM);
        assert!(knocked_out(&s));
        assert!(s.state().players[0].discard.contains(&makuhita));
        assert_eq!(s.state().players[1].prizes.len(), 5);
        assert_checks(&s);
    }

    #[test]
    fn it_is_supported() {
        let card = cards().of_print(LIVELY).unwrap();
        assert_eq!(status(card), Status::Supported(Review::Draft));
    }
}
