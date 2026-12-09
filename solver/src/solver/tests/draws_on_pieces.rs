//! Draws on pieces (ticket M6b 10, `docs/solver.md`, "Can attack goal (M6b)", "Draws on
//! pieces"): M6a's draw rules on the Can attack pieces. The draw groups keep apart the cards
//! of the ways left (Switch, the Energy of a short type up to the one card the attachment
//! needs, the outs that find them) and count the rest together. Each board is small, with the
//! prizes known (after a Poké Pad that found nothing), and the rules' odds are checked against
//! the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76) Retreat Cost 2; Mega Lucario ex (MEG-77) evolves
//! from Riolu, Mega Brave {F}{F}; Switch switches your Active with 1 of your Benched Pokémon;
//! the test-only Draw 4 Supporter: "Shuffle your hand into your deck. Then, draw 4 cards.";
//! Lunatone (MEG-74) Lunar Cycle: once during your turn, if you have Solrock in play, discard a
//! Basic Fighting Energy card from your hand: draw 3 cards (Retreat Cost 1); Solrock (MEG-75)
//! a Basic. Hariyama (a Stage 1 with no Makuhita in play) can't be played.

use super::can_attack::{add, attach, benched, can_attack, checked};
use super::inert::{LUNATONE, PSYCHIC, SOLROCK, SWITCH, contents, play_first};
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, in_hand as hand_ids, next_turn};
use crate::engine::{Command, Session};
use crate::solver::{GoalAnswer, LineStep, OptionPlay, Place};

pub(super) fn mega_brave() -> Goal {
    can_attack(MEGA_LUCARIO_EX, "Mega Brave")
}

pub(super) fn c(n: u32, k: u32) -> f64 {
    choose(n, k)
}

/// Going second, the prizes 6 Hariyama: `active` Active, Riolu on the Bench (and `bench`),
/// a Basic Fighting Energy attached to that Riolu on your first turn; on your second, Riolu
/// evolved into Mega Lucario ex (one Fighting Energy short for Mega Brave), after a Poké Pad
/// that found nothing, the attachment unused. In hand: the rest of `opening` (less the Energy
/// attached and Poké Pad) and Hariyama. The deck also holds `deck`.
pub(super) fn board(
    active: &'static str,
    bench: &[&'static str],
    opening_rest: &[&'static str],
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut opening = vec![active, RIOLU];
    opening.extend_from_slice(bench);
    opening.extend([FIGHTING, POKE_PAD]);
    opening.extend_from_slice(opening_rest);
    assert_eq!(opening.len(), 7, "{opening:?}");
    let mut list: Vec<(&'static str, u32)> = deck.to_vec();
    add(&mut list, &opening);
    add(&mut list, &[HARIYAMA, MEGA_LUCARIO_EX]);
    for _ in 0..6 {
        add(&mut list, &[HARIYAMA]);
    }
    let mut s = your_turn_1_going_second(
        contents(&list),
        &opening,
        1 + bench.len(),
        &[HARIYAMA; 6],
        HARIYAMA,
    );
    let riolu = benched(&s, 0);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, MEGA_LUCARIO_EX);
    let card = hand_ids(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: riolu }).unwrap();
    play_first(&mut s, POKE_PAD);
    s
}

/// Riolu Active with nothing attached (Retreat Cost 2: one attachment can't pay it), so the
/// Active piece's only way is Switch, in the deck. In hand: the Draw 4 Supporter, Hariyama and
/// `hand`.
pub(super) fn switch_needed(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut rest = vec![DRAW_4_SUPPORTER];
    rest.extend_from_slice(hand);
    while rest.len() < 3 {
        rest.push(HARIYAMA);
    }
    board(RIOLU, &[], &rest, deck)
}

pub(super) fn deck_size(s: &Session) -> u32 {
    s.state().players[0].deck.size()
}

/// The first chance step of the best line, and the commands before it.
fn first_draw(answer: &GoalAnswer) -> &LineStep {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let mut step = &tree.root;
    loop {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => step = next,
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { .. } => return step,
            LineStep::End { .. } => panic!("no draw"),
        }
    }
}

/// How many groups a chance step has: those with a line and those summed into no way.
fn group_count(step: &LineStep) -> usize {
    let LineStep::Chance { outcomes, no_way, .. } = step else {
        panic!("not a chance step");
    };
    outcomes.len() + no_way.as_ref().map_or(0, |n| n.count as usize)
}

#[test]
fn the_supporter_draws_for_switch_after_attaching_the_energy_lucario_needs() {
    // The Energy in the hand goes onto Mega Lucario ex before the shuffle; then the Draw 4
    // Supporter draws 4 of the deck and Hariyama shuffled back, looking for Switch.
    for switches in [1, 2] {
        let s = switch_needed(&[FIGHTING], &[(SWITCH, switches), (PSYCHIC, 7 - switches)]);
        let n = deck_size(&s) + 2;
        let expected = 1.0 - c(n - switches, 4) / c(n, 4);
        let (odds, answer) = checked(&s, &mega_brave());
        assert!(close(odds, expected), "{switches} Switch: {odds} vs {expected}");
        let draw = first_draw(&answer);
        // Groups by how many Switch: Psychic Energy and Hariyama are harmless.
        assert_eq!(group_count(draw), 1 + switches as usize);
    }
}

#[test]
fn a_second_fighting_energy_beyond_the_one_needed_is_harmless() {
    // No Energy in hand: the draw needs Switch and a Basic Fighting Energy. The Energy is
    // counted up to the one card the attachment needs, so 0, 1 or 2 drawn make 2 groups, not 3.
    let s = switch_needed(&[], &[(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 5)]);
    let n = deck_size(&s) + 3;
    // P(Switch and at least one of the 2 Energy in 4 of n).
    let expected = (c(1, 1) * (c(n - 1, 3) - c(n - 3, 3))) / c(n, 4);
    let (odds, answer) = checked(&s, &mega_brave());
    assert!(close(odds, expected), "{odds} vs {expected}");
    assert_eq!(group_count(first_draw(&answer)), 4);
}

/// Lunatone Active with nothing attached (Retreat Cost 1: the attachment Mega Lucario ex needs
/// is the only way to pay it), Solrock and Riolu on the Bench. In hand: a Basic Fighting
/// Energy, the Draw 4 Supporter (or Hariyama) and Hariyama.
fn lunar_cycle(supporter: bool, deck: &[(&'static str, u32)]) -> Session<'static> {
    let rest = if supporter {
        [FIGHTING, DRAW_4_SUPPORTER]
    } else {
        [FIGHTING, HARIYAMA]
    };
    board(LUNATONE, &[SOLROCK], &rest, deck)
}

#[test]
fn lunar_cycle_discarding_the_short_energy_tracks_both_and_matches_the_reference() {
    // Lunar Cycle discards the only Energy in hand, which Mega Lucario ex also needs: its 3
    // cards must bring Switch and another Basic Fighting Energy. Attaching it instead leaves
    // only Switch to find, with no draw: 0.
    let s = lunar_cycle(false, &[(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 4)]);
    let n = deck_size(&s);
    let expected = (c(n - 1, 2) - c(n - 3, 2)) / c(n, 3);
    let (odds, answer) = checked(&s, &mega_brave());
    assert!(close(odds, expected), "{odds} vs {expected}");
    // Switch drawn or not, a Basic Fighting Energy drawn or not.
    assert_eq!(group_count(first_draw(&answer)), 4);
}

#[test]
fn lunar_cycle_before_the_supporters_draw_matches_the_reference() {
    // Lunar Cycle first (then the Supporter in each group), or the Energy onto Mega Lucario ex
    // and the Supporter (then Lunar Cycle when it draws an Energy): both valued, the Energy
    // first better on both decks.
    for deck in [
        [(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 4)],
        [(SWITCH, 1), (FIGHTING, 4), (PSYCHIC, 2)],
    ] {
        let s = lunar_cycle(true, &deck);
        let (odds, answer) = checked(&s, &mega_brave());
        assert!(odds > 0.0, "{deck:?}");
        let GoalAnswer::Odds { tree, .. } = &answer else {
            panic!("already true");
        };
        let LineStep::Options { options, .. } = &tree.root else {
            panic!("{:?}", tree.root);
        };
        let words: Vec<_> = options
            .iter()
            .map(|o| (o.play, o.print.clone(), o.odds))
            .collect();
        assert_eq!(words.len(), 2, "{words:?}");
        assert_eq!((words[0].0, words[0].1.as_str()), (OptionPlay::Attach, FIGHTING));
        assert_eq!(
            (words[1].0, words[1].1.as_str()),
            (OptionPlay::UseAbility, LUNATONE)
        );
    }
}

#[test]
fn no_draw_board_raises_not_exact_or_goes_above_the_reference() {
    // Every board above with Mega Brave and In play goals, and a deck with Switch in hand
    // too: no error, never above the reference search (`checked`).
    let in_play = Goal::InPlay {
        cards: CardGroup {
            names: vec![name(MEGA_LUCARIO_EX)],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    };
    let boards = [
        switch_needed(&[FIGHTING], &[(SWITCH, 1), (PSYCHIC, 6)]),
        switch_needed(&[], &[(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 5)]),
        switch_needed(&[PSYCHIC], &[(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 4)]),
        lunar_cycle(false, &[(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 4)]),
        lunar_cycle(true, &[(SWITCH, 2), (FIGHTING, 1), (PSYCHIC, 4)]),
    ];
    for (i, s) in boards.iter().enumerate() {
        for goal in [mega_brave(), in_play.clone()] {
            eprintln!("board {i}, {goal:?}");
            checked(s, &goal);
        }
    }
}

// M6b 17: Can attack on the one loop, its draws and the getting rules shared with In hand.

#[test]
fn lunatone_benched_for_lunar_cycle_is_the_best_line_and_matches_the_reference() {
    // Riolu Active with nothing attached (Retreat Cost 2: no retreat way), Solrock on the
    // Bench, Mega Lucario ex one Fighting Energy short; Lunatone and a Basic Fighting Energy in
    // hand, Switch only in the deck. With no draw it is 0. Attaching the Energy leaves nothing
    // to pay Lunar Cycle's discard: Lunatone benched, Lunar Cycle discarding the Energy, and
    // its 3 cards bring Switch and another Basic Fighting Energy.
    let s = board(
        RIOLU,
        &[SOLROCK],
        &[LUNATONE, FIGHTING],
        &[(SWITCH, 1), (FIGHTING, 2), (PSYCHIC, 4)],
    );
    let n = deck_size(&s);
    let expected = (c(n - 1, 2) - c(n - 3, 2)) / c(n, 3);
    let (odds, answer) = checked(&s, &mega_brave());
    assert!(close(odds, expected), "{odds} vs {expected}");
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    // Lunatone benched, then Lunar Cycle (the attachment's line reaches nothing).
    let LineStep::Command { command, next, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let lunatone = crate::cards::testing::in_hand(&s, LUNATONE)[0];
    assert_eq!(*command, Command::PlayBasic { card: lunatone });
    assert!(
        matches!(&**next, LineStep::Command { command: Command::UseAbility { pokemon }, .. } if *pokemon == lunatone),
        "{next:?}"
    );
}

#[test]
fn the_table_of_draw_values_gives_a_pieces_goal_the_same_odds() {
    // Lunar Cycle or the Energy then the Supporter: draws inside draw groups, valued once by
    // their key (M6a 11), with no code of the pieces' own.
    let s = lunar_cycle(true, &[(SWITCH, 1), (FIGHTING, 4), (PSYCHIC, 2)]);
    let goal = mega_brave();
    let record = s.record().clone();
    let with = super::line_rules::question(&record, &goal);
    let without = crate::solver::Question {
        speed_ups: crate::solver::SpeedUps {
            transpositions: false,
            ..crate::solver::SpeedUps::ALL
        },
        ..super::line_rules::question(&record, &goal)
    };
    let run = |q: &crate::solver::Question| match crate::solver::rules_attempt(q, u64::MAX).unwrap() {
        crate::solver::Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            positions,
        } => (odds, positions),
        other => panic!("{other:?}"),
    };
    let ((odds, _), (plain, _)) = (run(&with), run(&without));
    assert!(close(odds, plain), "{odds} vs {plain}");
    let record = s.record();
    assert!(close(odds, odds_at(record, record.main_line_end(), &goal)));
}

// M6b 21: every draw is an option whenever a piece is missing, an attach trigger's too.

const ENRICHING: &str = "SSP-191"; // Provides {C}; attached from the hand: draw 4 cards

/// Going second, the prizes 6 Hariyama: Riolu Active with nothing attached (Retreat Cost 2: one
/// attachment can't pay it), Mega Lucario ex on the Bench with both its Fighting Energy (Mega
/// Brave {F}{F}), after a Poké Pad that found nothing, the attachment unused. Only Switch is
/// missing, in the deck. In hand: Enriching Energy, `third` and Hariyama.
fn enriching_for_switch(third: &'static str, deck: &[(&'static str, u32)]) -> Session<'static> {
    let opening = [RIOLU, RIOLU, FIGHTING, FIGHTING, POKE_PAD, ENRICHING, HARIYAMA];
    let mut list: Vec<(&'static str, u32)> = deck.to_vec();
    add(&mut list, &opening);
    add(&mut list, &[HARIYAMA, MEGA_LUCARIO_EX, third]);
    for _ in 0..6 {
        add(&mut list, &[HARIYAMA]);
    }
    let mut s = your_turn_1_going_second(contents(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let riolu = benched(&s, 0);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, MEGA_LUCARIO_EX);
    let card = hand_ids(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: riolu }).unwrap();
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, third);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn enriching_energy_is_attached_to_draw_for_switch() {
    // No piece needs the attachment: Enriching Energy's draw is the line's only draw, its 4
    // cards bringing Switch.
    for switches in [1, 2] {
        let s = enriching_for_switch(HARIYAMA, &[(SWITCH, switches), (PSYCHIC, 7 - switches)]);
        let n = deck_size(&s);
        let expected = 1.0 - c(n - switches, 4) / c(n, 4);
        let (odds, answer) = checked(&s, &mega_brave());
        assert!(close(odds, expected), "{switches} Switch: {odds} vs {expected}");
        let GoalAnswer::Odds { tree, .. } = &answer else {
            panic!("already true");
        };
        let LineStep::Command { command, .. } = &tree.root else {
            panic!("{:?}", tree.root);
        };
        let enriching = hand_ids(&s, ENRICHING)[0];
        assert!(
            matches!(command, Command::AttachEnergy { card, .. } if *card == enriching),
            "{command:?}"
        );
        // Shown with its groups, by how many Switch: none drawn has no way.
        let draw = first_draw(&answer);
        assert_eq!(group_count(draw), 1 + switches as usize);
        let LineStep::Chance { no_way, .. } = draw else {
            unreachable!()
        };
        assert!(no_way.is_some(), "{draw:?}");
    }
}

#[test]
fn enriching_energy_is_valued_beside_the_supporter() {
    // Enriching Energy first (then the Supporter when it misses), or the Supporter first (then
    // Enriching Energy): each draw is an option, the best equal to the reference search.
    let s = enriching_for_switch(DRAW_4_SUPPORTER, &[(SWITCH, 1), (PSYCHIC, 6)]);
    let (odds, answer) = checked(&s, &mega_brave());
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    let LineStep::Options { options, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let words: Vec<_> = options.iter().map(|o| (o.play, o.print.as_str())).collect();
    assert_eq!(
        words,
        [
            (OptionPlay::Attach, ENRICHING),
            (OptionPlay::KeepAttach, ENRICHING)
        ]
    );
    // Attached first: its 4 cards, then the Supporter's when they miss.
    let n = deck_size(&s);
    assert!(odds > 4.0 / f64::from(n), "{odds}");
    assert!(options[1].odds < odds, "{options:?}");
}
