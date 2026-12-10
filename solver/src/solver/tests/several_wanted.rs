//! Several wanted Pokémon: In play pieces (ticket M6b 33, `docs/solver.md`, "Several board parts
//! in one `and`"): an `and` whose board parts ask for more than one wanted Pokémon, at most one
//! of them asking for Energy. The board rules run for each wanted Pokémon; a play that takes no
//! contested limit is made at once, Bench room when short makes each use an option, and a play
//! that takes away what another part counts is an option beside holding it. Two wanted Pokémon
//! that must both be Active are 0%, the Active piece with no way. Each board is small and the
//! rules' odds are checked against the reference search's; each prints its positions.
//!
//! The cards, from their text: Riolu (MEG-76), Makuhita (MEG-72), Solrock (MEG-75) and
//! Dunsparce (PRE-79) are Basics; Mega Lucario ex (MEG-77) evolves from Riolu, Mega Brave
//! {F}{F}; Riolu's Retreat Cost is 2; Dudunsparce (PRE-80) evolves from Dunsparce, Run Away
//! Draw: "Once during your turn, you may draw 3 cards. If you drew any cards in this way,
//! shuffle this Pokémon and all attached cards into your deck." Switch switches your Active with
//! 1 of your Benched Pokémon. Poké Pad: search your deck for a Pokémon that doesn't have a Rule
//! Box. The test-only Draw 4 Supporter: "Shuffle your hand into your deck. Then, draw 4 cards."
//! A Pokémon put into play this turn can't evolve (the engine's timing rule). Hariyama (a Stage 1
//! with no Makuhita evolvable) can't be played.

use super::can_attack::{add, best_line, can_attack, competing_of, decklist, lucario, no_way_of};
use super::draws_on_pieces::{c, deck_size};
use super::in_play_piece::in_play;
use super::inert::{SOLROCK, SWITCH, play_first};
use super::line_rules::question;
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, in_hand as hand_ids};
use crate::engine::{Command, Session};
use crate::solver::{Attempt, GoalAnswer, LineStep, NoWay, OptionPlay, Piece, Place, rules_attempt};

fn and(parts: Vec<Goal>) -> Goal {
    Goal::And { parts }
}

/// The rules' answer and positions, after checking its odds equal the reference search's.
fn checked(s: &Session<'static>, goal: &Goal, board: &str) -> (f64, GoalAnswer) {
    let record = s.record().clone();
    let (answer, positions) = match rules_attempt(&question(&record, goal), u64::MAX).unwrap() {
        Attempt::Answer { answer, positions } => (answer, positions),
        other => panic!("{board}: {other:?}"),
    };
    let GoalAnswer::Odds { odds, .. } = &answer else {
        panic!("{board}: already true");
    };
    let reference = odds_at(&record, record.main_line_end(), goal);
    assert!(
        close(*odds, reference),
        "{board}: {odds} by the rules vs {reference}"
    );
    eprintln!("{board}: {odds} in {positions} positions");
    (*odds, answer)
}

/// Going second, your turn 2: Makuhita Active, `bench` on the Bench, Riolu and Solrock in the
/// hand. With Dunsparce on the Bench, it has evolved into Dudunsparce this turn.
fn two_basics(bench: &[&'static str]) -> Session<'static> {
    let mut opening = vec![MAKUHITA];
    opening.extend_from_slice(bench);
    opening.extend([RIOLU, SOLROCK]);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut list = Vec::new();
    add(&mut list, &opening);
    list.retain(|(p, _)| *p != HARIYAMA);
    let dunsparce = bench.contains(&DUNSPARCE);
    if dunsparce {
        add(&mut list, &[DUDUNSPARCE]);
    }
    let draw = if dunsparce { DUDUNSPARCE } else { HARIYAMA };
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench.len(), &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, draw);
    if dunsparce {
        let card = hand_ids(&s, DUDUNSPARCE)[0];
        let at = bench.iter().position(|&p| p == DUNSPARCE).unwrap();
        let onto = s.state().players[0].bench[at].stack[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
    }
    s
}

fn riolu_and_solrock() -> Goal {
    and(vec![
        in_play(RIOLU, Place::InPlay),
        in_play(SOLROCK, Place::InPlay),
    ])
}

#[test]
fn two_basics_with_room_for_both_are_benched_at_once() {
    let s = two_basics(&[MAKUHITA, MAKUHITA, MAKUHITA]);
    let (odds, answer) = checked(&s, &riolu_and_solrock(), "two Basics, two places");
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["bench Riolu", "bench Solrock"]);
}

#[test]
fn two_basics_with_one_bench_place_is_0_though_each_alone_holds() {
    let s = two_basics(&[MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA]);
    let (odds, answer) = checked(&s, &riolu_and_solrock(), "two Basics, one place");
    assert_eq!(odds, 0.0);
    // Each piece alone has a way: the two that compete for the one place are named.
    assert_eq!(no_way_of(&answer), None);
    assert_eq!(
        competing_of(&answer),
        [
            NoWay {
                name: "Riolu".into(),
                part: 0,
                piece: Piece::InPlay {
                    count: 1,
                    more: false
                },
            },
            NoWay {
                name: "Solrock".into(),
                part: 1,
                piece: Piece::InPlay {
                    count: 1,
                    more: false
                },
            },
        ]
    );
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    assert_eq!(tree.root, LineStep::End { reached: false });
    for part in [in_play(RIOLU, Place::InPlay), in_play(SOLROCK, Place::InPlay)] {
        assert_eq!(checked(&s, &part, "one of two Basics, one place").0, 1.0);
    }
}

#[test]
fn bench_room_when_short_makes_each_bench_an_option() {
    // One place and Dudunsparce on the Bench: either Basic is benched, then Run Away Draw makes
    // room for the other.
    let s = two_basics(&[MAKUHITA, MAKUHITA, MAKUHITA, DUNSPARCE]);
    let (odds, answer) = checked(&s, &riolu_and_solrock(), "two Basics, one place, Dudunsparce");
    assert_eq!(odds, 1.0);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    let LineStep::Options { options, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let benched: Vec<(OptionPlay, &str)> = options.iter().map(|o| (o.play, o.print.as_str())).collect();
    assert_eq!(
        benched,
        [(OptionPlay::Bench, RIOLU), (OptionPlay::Bench, SOLROCK)]
    );
}

/// Going second, your turn 2: Solrock Active, a Riolu benched last turn, Mega Lucario ex and
/// `hand` in the hand, the deck also holding `deck`; the prizes known (a Poké Pad that found
/// nothing).
fn old_riolu(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut opening = vec![SOLROCK, RIOLU, MEGA_LUCARIO_EX, POKE_PAD];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut list = deck.to_vec();
    add(&mut list, &opening);
    list.retain(|(p, _)| *p != HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    s
}

fn riolu_and_mega_lucario() -> Goal {
    and(vec![
        in_play(RIOLU, Place::InPlay),
        in_play(MEGA_LUCARIO_EX, Place::InPlay),
    ])
}

#[test]
fn the_old_riolu_evolves_and_the_new_one_is_benched() {
    // The Riolu benched this turn couldn't evolve: the old one does, and the new one is
    // benched for "Riolu in play".
    let s = old_riolu(&[RIOLU], &[]);
    let (odds, answer) = checked(&s, &riolu_and_mega_lucario(), "Riolu and Mega Lucario ex");
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        ["evolve into Mega Lucario ex", "bench Riolu"]
    );
}

#[test]
fn the_supporter_draws_for_the_riolu_the_evolve_took_away() {
    // Mega Lucario ex evolves the only Riolu, then the Draw 4 Supporter looks for a Riolu: the
    // need for Riolu comes back after the evolve.
    for riolu in [1, 2] {
        let s = old_riolu(&[DRAW_4_SUPPORTER], &[(RIOLU, riolu)]);
        let board = format!("Riolu and Mega Lucario ex, {riolu} Riolu in the deck, the Draw 4 Supporter");
        let (odds, answer) = checked(&s, &riolu_and_mega_lucario(), &board);
        // After the evolve the hand is the Supporter and the Hariyama: they go back.
        let n = deck_size(&s) + s.state().players[0].hand.len() as u32 - 2;
        let expected = 1.0 - c(n - riolu, 4) / c(n, 4);
        assert!(close(odds, expected), "{riolu} Riolu: {odds} vs {expected}");
        let line = best_line(&s, &answer);
        assert_eq!(
            line,
            ["evolve into Mega Lucario ex", "Draw 4 Supporter", "draw"],
            "{riolu}"
        );
    }
}

#[test]
fn can_attack_with_mega_lucario_ex_and_solrock_on_the_bench_found_by_a_search() {
    // Mega Lucario ex Benched short one Fighting, Riolu Active: Poké Pad finds Solrock, it is
    // benched, Switch and the attachment.
    let goal = and(vec![
        can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
        in_play(SOLROCK, Place::Bench),
    ]);
    let s = lucario(1, &[SWITCH, POKE_PAD], &[(SOLROCK, 1)]);
    let (odds, answer) = checked(&s, &goal, "Can attack and Solrock on the Bench");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    for play in [
        "Poké Pad",
        "bench Solrock",
        "Switch",
        "attach Basic Fighting Energy",
    ] {
        assert!(line.contains(&play.to_string()), "{play} not in {line:?}");
    }
}

#[test]
fn mega_lucario_ex_active_and_riolu_on_the_bench_by_one_switch_or_the_retreat() {
    // Riolu Active, Mega Lucario ex Benched: one switch meets both parts.
    let goal = and(vec![
        in_play(MEGA_LUCARIO_EX, Place::Active),
        in_play(RIOLU, Place::Bench),
    ]);
    let s = lucario(1, &[SWITCH], &[]);
    let (odds, answer) = checked(&s, &goal, "Mega Lucario ex Active and Riolu Benched, Switch");
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Switch"]);
    // No Switch: the Fighting Energy pays Riolu's retreat with the Psychic on it.
    let s = lucario(1, &[], &[]);
    let (odds, answer) = checked(&s, &goal, "Mega Lucario ex Active and Riolu Benched, retreat");
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        ["attach Basic Fighting Energy", "retreat"]
    );
}

#[test]
fn two_wanted_pokemon_that_must_both_be_active_are_0_naming_the_active_piece() {
    let s = lucario(1, &[SWITCH], &[]);
    // Either is named: neither can be Active with the other there.
    for goal in [
        and(vec![
            in_play(RIOLU, Place::Active),
            in_play(MEGA_LUCARIO_EX, Place::Active),
        ]),
        and(vec![
            can_attack(MEGA_LUCARIO_EX, "Mega Brave"),
            in_play(RIOLU, Place::Active),
        ]),
    ] {
        let (odds, answer) = checked(&s, &goal, "two Active wanted Pokémon");
        assert_eq!(odds, 0.0);
        let no_way = no_way_of(&answer).expect("a piece with no way");
        assert_eq!(no_way.piece, Piece::Active);
        assert_eq!(competing_of(&answer), []);
        assert!(
            ["Riolu", "Mega Lucario ex"].contains(&no_way.name.as_str()),
            "{no_way:?}"
        );
    }
}
