//! The Next turn horizon (ticket M6 14): the goal is checked at the end of your next turn,
//! after the opponent's turn played by the passive opponent (draw, then end turn) and Pokémon
//! Checkup after each turn. Expected values come from hand counts and the rules: your next
//! draw is one card from those you haven't seen, and your plays this turn are chosen before
//! you see it.

use super::*;
use crate::cards::testing::{Side, against, with_conditions, with_damage};
use crate::engine::Session;
use crate::game::Id;
use crate::game::action::ConditionKind;
use crate::solver::Place;

fn odds_by(record: &Record, goal: &Goal, horizon: Horizon, speed_ups: SpeedUps) -> f64 {
    let at = record.main_line_end();
    let (answer, _) = odds_with(cards(), record, at, goal, horizon, speed_ups).unwrap();
    number(answer)
}

/// The Next turn odds from the plain search, after checking that the speed-ups give the same.
fn next_turn_odds(record: &Record, goal: &Goal) -> f64 {
    let plain = odds_by(record, goal, Horizon::NextTurn, SpeedUps::NONE);
    let fast = odds_by(record, goal, Horizon::NextTurn, SpeedUps::ALL);
    assert!(
        close(fast, plain),
        "{goal:?}: {fast} with the speed-ups vs {plain}"
    );
    plain
}

fn in_play(print: &str, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least: 1,
        place,
    }
}

fn energy_on(pokemon: &str, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: name(pokemon),
        energy: None,
        at_least,
    }
}

fn active(s: &Session) -> Id {
    s.state().players[0].active.as_ref().unwrap().stack[0]
}

#[test]
fn a_goal_that_needs_next_turns_draw_has_odds_by_next_turn_and_none_this_turn() {
    // Makuhita Active, six Fighting in hand, Fighting drawn: no Riolu in hand and nothing to
    // draw or search with this turn. Next turn you draw one of the 52 cards you haven't seen
    // (46 in the deck, 6 prizes you don't know), 4 of them Riolu.
    let hand = [
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let deck = vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)];
    let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    let goal = in_hand(RIOLU, 1);
    assert_eq!(odds_by(record, &goal, Horizon::ThisTurn, SpeedUps::NONE), 0.0);
    assert!(close(next_turn_odds(record, &goal), 4.0 / 52.0));
}

#[test]
fn a_goal_needing_two_turns_of_energy_attachments_is_sure_by_next_turn() {
    // One Energy attachment a turn: Makuhita gets {F}{F} only by attaching this turn and next.
    let hand = [
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let deck = vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)];
    let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    let goal = energy_on(MAKUHITA, 2);
    assert_eq!(odds_by(record, &goal, Horizon::ThisTurn, SpeedUps::NONE), 0.0);
    assert_eq!(next_turn_odds(record, &goal), 1.0);
}

#[test]
fn this_turns_plays_are_chosen_before_next_turns_draw_is_known() {
    // Riolu Active, one Makuhita and five Fighting in hand, Fighting drawn. Goal: Hariyama in
    // play, or 2 Makuhita in hand. Benching Makuhita now lets a Hariyama drawn next turn
    // evolve it (4 Hariyama among the 52 unseen); keeping it wins on a Makuhita drawn (3
    // left). Only one of them can be chosen before the draw: the best is 4/52, not the 7/52
    // of choosing after seeing the draw.
    let hand = [RIOLU, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let deck = vec![
        (RIOLU.into(), 4),
        (MAKUHITA.into(), 4),
        (HARIYAMA.into(), 4),
        (FIGHTING.into(), 48),
    ];
    let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let goal = Goal::Or {
        parts: vec![in_play(HARIYAMA, Place::InPlay), in_hand(MAKUHITA, 2)],
    };
    assert!(close(next_turn_odds(s.record(), &goal), 4.0 / 52.0));
}

/// Riolu (80 HP, the deck's only one) Active with `damage`, Makuhita on the Bench (or not),
/// Fighting in hand, at your first turn's commands.
fn riolu_damaged(damage: u32, poisoned: bool, bench: usize) -> Session<'static> {
    let hand = [RIOLU, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let deck = vec![(RIOLU.into(), 1), (MAKUHITA.into(), 4), (FIGHTING.into(), 55)];
    let s = your_turn_1(deck, &hand, bench, &[FIGHTING; 6], FIGHTING);
    let s = with_damage(&s, active(&s), damage);
    if poisoned {
        with_conditions(&s, active(&s), &[ConditionKind::Poisoned])
    } else {
        s
    }
}

#[test]
fn a_poisoned_pokemon_knocked_out_at_checkup_is_gone_by_next_turn() {
    // Poison puts a damage counter on Riolu at each Checkup: after your turn and after the
    // opponent's. With 60 damage that's 80, its HP: Knocked Out before your next turn, and
    // there's no other Riolu in the deck. Makuhita, promoted, stays in play.
    let goal = in_play(RIOLU, Place::InPlay);
    let unharmed = riolu_damaged(60, false, 1);
    assert_eq!(next_turn_odds(unharmed.record(), &goal), 1.0);
    let poisoned = riolu_damaged(60, true, 1);
    assert_eq!(next_turn_odds(poisoned.record(), &goal), 0.0);
    assert_eq!(
        next_turn_odds(poisoned.record(), &in_play(MAKUHITA, Place::Active)),
        1.0
    );
    // With 50 damage it ends at 70 and survives.
    let survives = riolu_damaged(50, true, 1);
    assert_eq!(next_turn_odds(survives.record(), &goal), 1.0);
}

#[test]
fn with_no_pokemon_left_after_a_checkup_knock_out_the_goal_fails() {
    // Riolu Active alone, Makuhita in hand: kept there, the Knock Out leaves you with no
    // Pokémon and you lose, Makuhita in hand or not. Benched, it's promoted and in play, and
    // Makuhita is in hand again only on drawing one of the 3 left among the 52 unseen.
    let s = riolu_damaged(60, true, 0);
    assert_eq!(next_turn_odds(s.record(), &in_play(MAKUHITA, Place::InPlay)), 1.0);
    assert!(close(
        next_turn_odds(s.record(), &in_hand(MAKUHITA, 1)),
        3.0 / 52.0
    ));
}

#[test]
fn an_opponent_with_a_real_deck_plays_nothing_on_their_turn() {
    // The opponent has Riolu and Makuhita in hand, which they could bench, and Fighting to
    // attach: the passive opponent only draws and ends the turn. You draw one of the 52 cards
    // you haven't seen next turn, 4 of them Riolu.
    let theirs = vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)];
    let s = against(
        0,
        Side {
            deck: vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)],
            hand: &[
                MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
            ],
            bench: 0,
            prizes: &[FIGHTING; 6],
            draw: FIGHTING,
        },
        Side {
            deck: theirs,
            hand: &[MAKUHITA, RIOLU, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING],
            bench: 0,
            prizes: &[FIGHTING; 6],
            draw: FIGHTING,
        },
    );
    let seen = crate::cards::testing::as_you_saw_it(&s, 0);
    assert!(close(
        next_turn_odds(seen.record(), &in_hand(RIOLU, 1)),
        4.0 / 52.0
    ));
}
