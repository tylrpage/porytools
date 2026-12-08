// Brave Bangle (WHT-80): "If the Pokémon this card is attached to doesn't have a Rule Box, the
// attacks it uses do 30 more damage to your opponent's Active Pokémon ex (before applying
// Weakness and Resistance). (Pokémon ex, Pokémon V, etc. have Rule Boxes.)"
// Damage done (damage step 2) to the opponent's Active ex, while the holder has no Rule Box.
// Declared now and applied with the damage order (M8); no offered goal reads damage yet, so
// the card is supported (ADR 0006).

card! {
    name: "Brave Bangle",
    print: "WHT-80",
    review: Draft,
    tool: damage_done(30)
        .to(opponents_active().that(pokemon().ex()))
        .when_holder(pokemon().without_rule_box()),
}

#[cfg(test)]
mod tests {
    use crate::cards::support::{Offered, Part};
    use crate::cards::testing::*;
    use crate::cards::{Review, Status, status, status_against};
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::action::ChangeKind;
    use crate::solver::{GoalKind, Horizon};

    const BANGLE: &str = "WHT-80";
    const RIOLU: &str = "SCR-81"; // Punch {F}{C}, 30
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn bangle_onto_active(s: &mut Session) {
        let card = in_hand(s, BANGLE)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(_) = s.pause() {
            s.answer(&[Pick::Card(onto)]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(
            s.state().players[0].active.as_ref().unwrap().attached.len() == 3,
            "two Energy and the Bangle"
        );
    }

    #[test]
    fn it_declares_30_more_damage_to_the_opponents_active_ex_while_the_holder_has_no_rule_box() {
        use crate::cards::dsl::pokemon;
        use crate::engine::continuous::Source;
        use crate::engine::{Amount, ContinuousEffect, ContinuousKind, ModifierKind, Role, Target};
        assert_eq!(
            super::def().continuous,
            vec![ContinuousEffect {
                source: Source::Attached,
                target: Target {
                    role: Role::OpponentsActive,
                    filter: Some(pokemon().ex()),
                    is: None,
                },
                condition: Some(pokemon().without_rule_box()),
                holder_is: None,
                kind: ContinuousKind::Modifier(ModifierKind::DamageDone(Amount::By(30))),
            }]
        );
    }

    #[test]
    fn pokemon_ex_are_the_cards_with_the_ex_tag_mega_evolution_ones_too() {
        use crate::cards::dsl::pokemon;
        let cards = cards();
        let ex = pokemon().ex();
        assert!(ex.passes(cards.of_print("PRE-28").unwrap())); // Pikachu ex
        assert!(ex.passes(cards.of_print("ASC-113").unwrap())); // Mega Lucario ex
        assert!(!ex.passes(cards.of_print(RIOLU).unwrap()));
    }

    #[test]
    fn attached_to_riolu_punch_does_its_printed_30_to_a_pokemon_that_is_not_ex() {
        // The passive opponent's placeholder isn't a Pokémon ex, so the Bangle adds nothing
        // (and the damage order applies it only from M8).
        let mut s = with_attached_and_hand(RIOLU, &[MAKUHITA], &[FIGHTING, FIGHTING], &[BANGLE]);
        bangle_onto_active(&mut s);
        let target = opponents_active(&s);
        let changes = attack(&mut s, 0);
        assert!(changes.contains(&ChangeKind::Damage {
            pokemon: target,
            amount: 30
        }));
        assert_checks(&s);
    }

    #[test]
    fn it_is_supported_against_the_offered_goals_and_unsupported_once_a_goal_reads_damage() {
        let card = cards().of_print(BANGLE).unwrap();
        assert_eq!(status(card), Status::Supported(Review::Draft));
        let with_damage = Offered {
            goals: &[GoalKind::InHand, GoalKind::Damage],
            horizons: &[Horizon::ThisTurn],
        };
        assert_eq!(status_against(card, &with_damage), Status::Unsupported);
        // Its one declared part: the damage, not applied yet.
        let parts = crate::cards::support::parts(card);
        assert!(parts.iter().any(|p: &Part| !p.applied));
    }
}
