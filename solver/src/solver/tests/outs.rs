//! The goal's outs (ticket M6 22) on small boards, from the cards' text.

use super::*;
use crate::engine::{Command, Session};
use crate::solver::{OutKind, outs};

const NIGHT_STRETCHER: &str = "ASC-196"; // A Pokémon or Basic Energy from the discard pile
const LILLIES: &str = "ASC-192"; // Shuffle your hand in, draw 6 (8 with 6 prizes)
const MEOWTH_EX: &str = "POR-62"; // Benched from the hand: search for a Supporter

/// The goal's outs at the session's last node, by print with their kind.
fn outs_now(s: &Session, goal: &Goal) -> Vec<(String, OutKind)> {
    let record = s.record();
    let found = outs(cards(), record, record.main_line_end(), goal).unwrap();
    found.outs.into_iter().map(|o| (o.print, o.kind)).collect()
}

fn is_out(s: &Session, goal: &Goal, print: &str) -> bool {
    outs_now(s, goal).iter().any(|(p, _)| p == print)
}

fn deck_with(extra: &[(&str, u32)]) -> Contents {
    let mut deck: Contents = vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4)];
    deck.extend(extra.iter().map(|(p, n)| (p.to_string(), *n)));
    let fighting = 60 - deck.iter().map(|(_, n)| n).sum::<u32>();
    deck.push((FIGHTING.into(), fighting));
    deck
}

#[test]
fn night_stretcher_is_an_out_only_while_a_goal_card_is_in_the_discard_pile() {
    let hand = [MAKUHITA, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1(
        deck_with(&[(NIGHT_STRETCHER, 4)]),
        &hand,
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let riolu = crate::cards::testing::in_hand(&s, RIOLU)[0];
    assert!(
        !is_out(&s, &in_hand(RIOLU, 2), NIGHT_STRETCHER),
        "no Riolu in the discard pile"
    );
    let s = with_in_discard(&s, &[riolu]);
    assert!(
        outs_now(&s, &in_hand(RIOLU, 1)).contains(&(NIGHT_STRETCHER.into(), OutKind::Recovery)),
        "Riolu in the discard pile"
    );
}

#[test]
fn a_drawing_supporter_is_an_out_until_the_turns_supporter_is_played() {
    let hand = [
        MAKUHITA,
        BLANK_SUPPORTER,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let mut s = your_turn_1_going_second(
        deck_with(&[(LILLIES, 4), (BLANK_SUPPORTER, 1)]),
        &hand,
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let goal = in_hand(RIOLU, 1);
    assert!(outs_now(&s, &goal).contains(&(LILLIES.into(), OutKind::Draw)));
    let card = crate::cards::testing::in_hand(&s, BLANK_SUPPORTER)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    assert!(!is_out(&s, &goal, LILLIES), "the Supporter is played");
}

#[test]
fn a_search_is_an_out_while_it_can_find_an_out() {
    // Meowth ex searches for a Supporter: an out while Lillie's Determination (which draws)
    // is one, so until the turn's Supporter is played; never with only a blank Supporter to
    // find. And it's an out for a goal naming a Supporter, as any search for a goal card.
    let hand = [
        MAKUHITA,
        BLANK_SUPPORTER,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let deck = deck_with(&[(LILLIES, 4), (MEOWTH_EX, 1), (BLANK_SUPPORTER, 1)]);
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let riolu = in_hand(RIOLU, 1);
    assert!(outs_now(&s, &riolu).contains(&(MEOWTH_EX.into(), OutKind::Search)));
    assert!(outs_now(&s, &in_hand(LILLIES, 1)).contains(&(MEOWTH_EX.into(), OutKind::Search)));
    let card = crate::cards::testing::in_hand(&s, BLANK_SUPPORTER)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    assert!(!is_out(&s, &riolu, MEOWTH_EX), "the Supporter is played");

    let deck = deck_with(&[(MEOWTH_EX, 1), (BLANK_SUPPORTER, 2)]);
    let s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    assert!(!is_out(&s, &riolu, MEOWTH_EX), "only a blank Supporter to find");
}

#[test]
fn a_result_carries_the_goals_outs() {
    let hand = [
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let s = your_turn_1(
        deck_with(&[(ULTRA_BALL, 4)]),
        &hand,
        0,
        &[FIGHTING; 6],
        ULTRA_BALL,
    );
    let record = s.record();
    let goal = in_hand(RIOLU, 1);
    let at = record.main_line_end();
    let answer = crate::solver::line_tree(cards(), record, at, &goal, Horizon::ThisTurn).unwrap();
    let crate::solver::GoalAnswer::Odds { outs: shown, .. } = answer else {
        panic!("already true");
    };
    assert_eq!(shown, outs(cards(), record, at, &goal).unwrap());
    let prints: Vec<&str> = shown.outs.iter().map(|o| o.print.as_str()).collect();
    assert_eq!(prints, [RIOLU, ULTRA_BALL]);
}
