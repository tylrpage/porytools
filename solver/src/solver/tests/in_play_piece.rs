//! The In play piece (ticket M6b 09, `docs/solver.md`, "Pieces and ways"): X in play, or its
//! Basic and the evolution chain, or Rare Candy for a Stage 2. Its ways: already in play,
//! evolving (not a Pokémon put into play this turn, the engine's timing rule), Rare Candy, and
//! the searches that find the chain's cards. In play goals (in play, Active, Bench) use pieces
//! (a) and (b). Each board is small, with the prizes known (after a Poké Pad that found
//! nothing), and the rules' odds are checked against the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76), Basic; Mega Lucario ex (MEG-77) evolves from
//! Riolu, Aura Jab {F}; Ultra Ball: discard 2 other cards from your hand, search your deck for
//! a Pokémon; Dreepy (ASC-158), Basic; Drakloak evolves from Dreepy; Dragapult ex (ASC-160),
//! Stage 2, evolves from Drakloak, Jet Headbutt {C}; Rare Candy: choose 1 of your Basic Pokémon
//! in play (not one put into play this turn, not on your first turn) and put a Stage 2 from
//! your hand that evolves from it onto it.

use super::can_attack::{add, attach, best_line, can_attack, checked, decklist, no_way_of, outs_of};
use super::inert::play_first;
use super::*;
use crate::engine::{Command, Session};
use crate::solver::{GoalAnswer, LineStep, NoWay, OutKind, OutPlace, Piece, Place};

pub(super) const RARE_CANDY: &str = "MEG-125";
pub(super) const DREEPY: &str = "ASC-158";
pub(super) const DRAGAPULT_EX: &str = "ASC-160";

fn aura_jab() -> Goal {
    can_attack(MEGA_LUCARIO_EX, "Aura Jab")
}

pub(super) fn in_play(print: &str, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![print.into()],
        },
        at_least: 1,
        place,
    }
}

/// Going second: `basic` Active with a Fighting Energy attached last turn, at your commands
/// after a Poké Pad that found nothing (the prizes known), this turn's attachment unused. In
/// hand: `hand`; the deck also holds `deck`.
pub(super) fn board(
    basic: &'static str,
    hand: &[&'static str],
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut list = deck.to_vec();
    add(&mut list, &[basic, FIGHTING, POKE_PAD]);
    // Hariyama fills the decklist.
    let others: Vec<&'static str> = hand.iter().copied().filter(|&p| p != HARIYAMA).collect();
    add(&mut list, &others);
    let mut opening = vec![basic, FIGHTING, POKE_PAD];
    opening.extend_from_slice(hand);
    let drawn = opening.split_off(opening.len().min(7));
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let pk = s.state().players[0].active.as_ref().unwrap().stack[0];
    attach(&mut s, FIGHTING, pk);
    next_turn(&mut s, drawn.first().copied().unwrap_or(HARIYAMA));
    for &print in drawn.iter().skip(1) {
        next_turn(&mut s, print);
    }
    play_first(&mut s, POKE_PAD);
    s
}

// Evolving step by step.

#[test]
fn a_search_finds_mega_lucario_ex_and_riolu_evolves_into_it() {
    let s = board(RIOLU, &[ULTRA_BALL, HARIYAMA, HARIYAMA], &[(MEGA_LUCARIO_EX, 1)]);
    let (odds, answer) = checked(&s, &aura_jab());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line[0], "Ultra Ball");
    assert_eq!(line.last().unwrap(), "evolve into Mega Lucario ex");
    let outs = outs_of(&answer);
    for out in [
        (MEGA_LUCARIO_EX.into(), OutPlace::Deck, OutKind::Named),
        (ULTRA_BALL.into(), OutPlace::Hand, OutKind::Search),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

/// Going second: Makuhita Active, at your commands after a Poké Pad that found nothing, a
/// Riolu benched this turn; `old_riolu` a Riolu benched last turn too. Mega Lucario ex and
/// Hariyama in hand.
fn riolu_benched_this_turn(old_riolu: bool) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 1), (RIOLU, 2), (MEGA_LUCARIO_EX, 1), (POKE_PAD, 1)];
    if !old_riolu {
        list[1].1 = 1;
    }
    let opening = [
        MAKUHITA,
        if old_riolu { RIOLU } else { HARIYAMA },
        HARIYAMA,
        POKE_PAD,
        MEGA_LUCARIO_EX,
        HARIYAMA,
        HARIYAMA,
    ];
    let bench = usize::from(old_riolu);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, RIOLU);
    let riolu = crate::cards::testing::in_hand(&s, RIOLU)[0];
    s.submit(Command::PlayBasic { card: riolu }).unwrap();
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn a_riolu_benched_this_turn_cant_evolve_so_its_the_in_play_piece_with_no_way() {
    let s = riolu_benched_this_turn(false);
    for goal in [aura_jab(), in_play(MEGA_LUCARIO_EX, Place::InPlay)] {
        let (odds, answer) = checked(&s, &goal);
        assert_eq!(odds, 0.0);
        assert_eq!(
            no_way_of(&answer),
            Some(NoWay {
                name: "Mega Lucario ex".into(),
                part: 0,
                piece: Piece::InPlay {
                    count: 1,
                    more: false
                },
            })
        );
        assert_eq!(outs_of(&answer), []);
    }
}

#[test]
fn with_a_riolu_from_last_turn_too_that_one_evolves() {
    let s = riolu_benched_this_turn(true);
    let (odds, answer) = checked(&s, &in_play(MEGA_LUCARIO_EX, Place::Bench));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["evolve into Mega Lucario ex"]);
    assert_eq!(
        outs_of(&answer),
        [(MEGA_LUCARIO_EX.into(), OutPlace::Hand, OutKind::Named)]
    );
    // Mega Lucario ex Active: then Switch it in too, and there is none.
    let (odds, answer) = checked(&s, &in_play(MEGA_LUCARIO_EX, Place::Active));
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Mega Lucario ex".into(),
            part: 0,
            piece: Piece::Active,
        })
    );
}

// Rare Candy for a Stage 2.

pub(super) fn jet_headbutt() -> Goal {
    can_attack(DRAGAPULT_EX, "Jet Headbutt")
}

#[test]
fn rare_candy_in_hand_and_a_search_for_the_stage_2_evolve_dreepy() {
    let s = board(
        DREEPY,
        &[RARE_CANDY, ULTRA_BALL, HARIYAMA, HARIYAMA],
        &[(DRAGAPULT_EX, 1)],
    );
    let (odds, answer) = checked(&s, &jet_headbutt());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line[0], "Ultra Ball");
    assert!(line.contains(&"Rare Candy".to_string()), "{line:?}");
    let outs = outs_of(&answer);
    for out in [
        (DRAGAPULT_EX.into(), OutPlace::Deck, OutKind::Named),
        (RARE_CANDY.into(), OutPlace::Hand, OutKind::Named),
        (ULTRA_BALL.into(), OutPlace::Hand, OutKind::Search),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

#[test]
fn with_no_search_the_stage_2_in_the_deck_is_an_out_and_there_is_no_line_with_no_draw() {
    let s = board(DREEPY, &[RARE_CANDY, HARIYAMA], &[(DRAGAPULT_EX, 1)]);
    let (odds, answer) = checked(&s, &jet_headbutt());
    assert_eq!(odds, 0.0);
    assert_eq!(no_way_of(&answer), None);
    let outs = outs_of(&answer);
    for out in [
        (DRAGAPULT_EX.into(), OutPlace::Deck, OutKind::Named),
        (RARE_CANDY.into(), OutPlace::Hand, OutKind::Named),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

#[test]
fn a_dreepy_benched_this_turn_cant_take_rare_candy() {
    // Dreepy Active from last turn has a way; with Makuhita Active and Dreepy benched this
    // turn, none.
    let s = board(MAKUHITA, &[DREEPY, RARE_CANDY, DRAGAPULT_EX, HARIYAMA], &[]);
    let mut s = s;
    let dreepy = crate::cards::testing::in_hand(&s, DREEPY)[0];
    s.submit(Command::PlayBasic { card: dreepy }).unwrap();
    let (odds, answer) = checked(&s, &in_play(DRAGAPULT_EX, Place::InPlay));
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Dragapult ex".into(),
            part: 0,
            piece: Piece::InPlay {
                count: 1,
                more: false
            },
        })
    );
}

// In play goals.

pub(super) fn in_hand_of(print: &str, at_least: u32) -> Goal {
    Goal::InHand {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![print.into()],
        },
        at_least,
    }
}

/// The session at the end of the answer's line (its first option at each options step).
pub(super) fn line_end(s: &Session<'static>, answer: &GoalAnswer) -> Session<'static> {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let mut at = s.clone();
    let mut step = &tree.root;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                at.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            _ => return at,
        }
    }
}

#[test]
fn mega_lucario_ex_active_alone_and_with_rare_candy_kept_in_hand() {
    // In hand: Ultra Ball, Rare Candy and four Hariyama. Ultra Ball discards 2 other cards.
    let s = board(RIOLU, &[ULTRA_BALL, RARE_CANDY], &[(MEGA_LUCARIO_EX, 1)]);
    let active = in_play(MEGA_LUCARIO_EX, Place::Active);
    let (odds, answer) = checked(&s, &active);
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer).last().unwrap(),
        "evolve into Mega Lucario ex"
    );

    // Rare Candy in hand too: Ultra Ball discards two Hariyama.
    let both = Goal::And {
        parts: vec![active.clone(), in_hand_of(RARE_CANDY, 1)],
    };
    let (odds, answer) = checked(&s, &both);
    assert_eq!(odds, 1.0);
    let end = line_end(&s, &answer);
    assert_eq!(crate::cards::testing::in_hand(&end, RARE_CANDY).len(), 1);
    assert_eq!(crate::cards::testing::in_hand(&end, HARIYAMA).len(), 2);

    // And three Hariyama in hand: Ultra Ball can't discard 2 other cards and keep them.
    let all = Goal::And {
        parts: vec![active, in_hand_of(RARE_CANDY, 1), in_hand_of(HARIYAMA, 3)],
    };
    let (odds, _) = checked(&s, &all);
    assert_eq!(odds, 0.0);
}
