//! A full Bench and a Basic X to bench (ticket #89, `docs/solver.md`, "Pieces and ways"): the
//! way is dead and the In play piece has no way, unless a card seen can make room this turn (an
//! effect that takes one of the player's Benched Pokémon out of play). The no-way claim and the
//! loop's dead-way check read Bench room the same way.
//!
//! The cards, from their text: Makuhita (MEG-72) and Riolu (MEG-76), Basics; Hariyama evolves
//! from Makuhita; Dunsparce (PRE-79), Basic; Dudunsparce (PRE-80) evolves from Dunsparce,
//! Ability Run Away Draw: "Once during your turn, you may draw 3 cards. If you drew any cards
//! in this way, shuffle this Pokémon and all attached cards into your deck."

use super::can_attack::{best_line, checked, decklist, no_way_of};
use super::in_play_piece::in_play;
use super::*;
use crate::engine::{Command, Session};
use crate::solver::{NoWay, Piece, Place};

/// Going second, your turn 2: Makuhita Active, a full Bench (four Makuhita and `fifth`), Riolu
/// drawn this turn. With `fifth` Dunsparce, it has evolved into Dudunsparce this turn.
fn full_bench(fifth: &'static str) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 5), (RIOLU, 1)];
    let mut opening = vec![MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, fifth, HARIYAMA];
    if fifth == DUNSPARCE {
        list.extend([(DUNSPARCE, 1), (DUDUNSPARCE, 1)]);
        opening[6] = DUDUNSPARCE;
    } else {
        list[0].1 += 1;
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 5, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, RIOLU);
    if fifth == DUNSPARCE {
        let card = crate::cards::testing::in_hand(&s, DUDUNSPARCE)[0];
        let onto = s.state().players[0].bench[4].stack[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
    }
    s
}

#[test]
fn a_full_bench_with_nothing_to_make_room_names_the_in_play_piece() {
    let s = full_bench(MAKUHITA);
    for place in [Place::InPlay, Place::Bench] {
        let (odds, answer) = checked(&s, &in_play(RIOLU, place));
        assert_eq!(odds, 0.0);
        assert_eq!(
            no_way_of(&answer),
            Some(NoWay {
                name: "Riolu".into(),
                part: 0,
                piece: Piece::InPlay {
                    count: 1,
                    more: false
                },
            })
        );
    }
}

#[test]
fn dudunsparce_benched_can_make_room_so_riolu_is_benched_after_run_away_draw() {
    let s = full_bench(DUNSPARCE);
    for place in [Place::InPlay, Place::Bench] {
        let (odds, answer) = checked(&s, &in_play(RIOLU, place));
        assert_eq!(odds, 1.0);
        assert_eq!(no_way_of(&answer), None);
        // Run Away Draw first; then its draw, after which Riolu is benched.
        let line = best_line(&s, &answer);
        assert!(line[0].starts_with("UseAbility"), "{line:?}");
        assert_eq!(line[1..], ["draw"]);
    }
}
