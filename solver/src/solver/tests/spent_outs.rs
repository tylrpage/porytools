//! Spent outs stop tracking cards (ticket M6a 15, `docs/solver.md`, "Outs", Spent and "Why
//! spent is exact"; ADR 0005): the harmless test and the draw groups read the outs not spent
//! from the position, so a card a discard filter passes or an effect reads in play is tracked
//! only while it is a requirement of an out not spent. Expected odds are from the reference
//! search, and ticket M6a 13's numbers for the Lunar Cycle board.

use super::draw_before_shuffle::{lunar_cycle_draw_4_and, reference};
use super::line_rules::answer;
use super::*;
use crate::engine::{Command, Outcome, Session};

const PSYCHIC: &str = "MEE-5";
use crate::solver::{GoalAnswer, LineStep};

/// Ticket 11's Lunar Cycle board with Blank Supporters: Lunatone Active, Solrock on the Bench;
/// a Basic Fighting Energy, 2 Blank Supporters and the Draw 4 Supporter in hand, a Blank
/// Supporter drawn for the turn. The deck: 2 Riolu, 3 Basic Fighting Energy, 3 Psychic Energy
/// and 3 Blank Supporters, with `more` in place of as many Blank Supporters.
fn blank_supporters_and_3_energy(more: &[(&'static str, u32)]) -> Session<'static> {
    let mut rest = vec![(FIGHTING, 3), (PSYCHIC, 3), (BLANK_SUPPORTER, 3)];
    for &(print, n) in more {
        rest[2].1 -= n;
        rest.push((print, n));
    }
    lunar_cycle_draw_4_and(
        [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
        1,
        BLANK_SUPPORTER,
        &rest,
    )
}

/// Whether, in a group of Lunar Cycle's draw that drew a Basic Fighting Energy, the line
/// attaches an Energy before the Supporter's draw. The hand's Basic Fighting Energy paid for
/// Lunar Cycle, so the Energy attached is a drawn one (the group's example may hold a Psychic
/// Energy too: which of the groups with that line the tree shows follows the table of draw
/// values).
fn attaches_a_drawn_energy_before_the_supporter(step: &LineStep) -> bool {
    fn attaches(step: &LineStep) -> bool {
        match step {
            LineStep::Command { command, next, .. } => {
                matches!(command, Command::AttachEnergy { .. }) || attaches(next)
            }
            LineStep::Choice { next, .. } => attaches(next),
            LineStep::Options { options, .. } => options.iter().any(|o| attaches(&o.line)),
            LineStep::Chance { .. } | LineStep::End { .. } => false,
        }
    }
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => {
            attaches_a_drawn_energy_before_the_supporter(next)
        }
        LineStep::Options { options, .. } => options
            .iter()
            .any(|o| attaches_a_drawn_energy_before_the_supporter(&o.line)),
        LineStep::Chance { outcomes, .. } => outcomes.iter().any(|o| {
            let Outcome::Cards(drawn) = &o.outcome else {
                return false;
            };
            drawn.iter().any(|p| p == FIGHTING) && o.next.as_deref().is_some_and(attaches)
        }),
        LineStep::End { .. } => false,
    }
}

#[test]
fn once_lunar_cycle_is_used_a_drawn_energy_is_attached_before_the_supporters_shuffle() {
    let s = blank_supporters_and_3_energy(&[]);
    assert_eq!(s.state().players[0].deck.size(), 11);
    let goal = in_hand(RIOLU, 1);
    let reference = reference(&s, &goal);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    eprintln!("rules {odds}, reference {reference}");
    assert!(
        (reference - 0.7648).abs() < 5e-5,
        "{reference} vs ticket 13's 76.48%"
    );
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
    assert!(
        attaches_a_drawn_energy_before_the_supporter(&tree.root),
        "no drawn Energy attached before the Supporter"
    );
}

#[test]
fn two_riolu_on_that_board_misses_attaching_the_hands_energy_before_the_supporter() {
    // The reference's 17.20% attaches the hand's Basic Fighting Energy before the Draw 4
    // Supporter (one card fewer shuffled in) and uses Lunar Cycle only if the draw brings
    // another: worked by hand, 1 − … over a 14-card deck of 2 Riolu, 3 Fighting, 3 Psychic and
    // 6 Blank Supporters, 0.17203. No rule plays a requirement card the hand covers as a thin,
    // so the rules keep it for Lunar Cycle: Draw 4 first over a 15-card deck, 0.16140.
    let s = blank_supporters_and_3_energy(&[]);
    let goal = in_hand(RIOLU, 2);
    let reference = reference(&s, &goal);
    let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert!((reference - 0.17203).abs() < 5e-5, "{reference}");
    assert!((odds - 0.16140).abs() < 5e-5, "{odds}");
}

/// Whether an entry of the draw after the line's first command (Lunar Cycle's, on the boards
/// that use it first) is told apart by its count of the print.
fn first_draw_names(step: &LineStep, print: &str) -> bool {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => first_draw_names(next, print),
        LineStep::Options { options, .. } => first_draw_names(&options[0].line, print),
        LineStep::Chance { outcomes, .. } => outcomes.iter().any(|o| {
            o.group
                .iter()
                .flatten()
                .any(|cards| cards.count > 0 && cards.prints.iter().any(|p| p == print))
        }),
        LineStep::End { .. } => panic!("no draw"),
    }
}

#[test]
fn a_second_ability_that_needs_the_energy_still_in_the_deck_keeps_it_tracked() {
    // Energy Draw 2 Pokémon, in the deck, can still be benched and discard a Basic Fighting
    // Energy after Lunar Cycle is used: Lunar Cycle's draw still tells its groups apart by the
    // Energy, which it doesn't without that Pokémon. No Psychic Energy in the deck: with
    // some, a second draw before the shuffle (Energy Draw 2 after Lunar Cycle) splits the
    // Psychic Energy the first counted as playable, an error of its own
    // (`SolveError::NotExact`, found here, there before this rule).
    let board = |more: u32| {
        let mut rest = vec![(FIGHTING, 3), (BLANK_SUPPORTER, 6 - more)];
        if more > 0 {
            rest.push((ENERGY_DRAW_2_POKEMON, more));
        }
        lunar_cycle_draw_4_and(
            [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
            1,
            BLANK_SUPPORTER,
            &rest,
        )
    };
    let goal = in_hand(RIOLU, 1);
    for (more, tracked) in [(1, true), (0, false)] {
        let s = board(more);
        let reference = reference(&s, &goal);
        let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        eprintln!("{more} Energy Draw 2 Pokémon: rules {odds}, reference {reference}");
        assert_eq!(
            first_draw_names(&tree.root, FIGHTING),
            tracked,
            "{more} Energy Draw 2 Pokémon"
        );
        // Below the reference with it: a requirement card played as a thin before the shuffle
        // is a line no rule proposes yet (as for "2 Riolu" above).
        assert!(
            odds <= reference + 1e-9,
            "{odds} above the reference's {reference}"
        );
    }
}

/// Going second, Makuhita Active, the Draw 4 Supporter and 5 Psychic Energy in hand, a Psychic
/// Energy drawn for the turn. The deck: 3 Riolu, 2 Energy Draw 3 Supporters, Makuhita, 4
/// `others` and Psychic Energy.
fn draw_4_with_energy_draw_3_supporters_in_the_deck(others: &'static str) -> Session<'static> {
    let list = vec![
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (ENERGY_DRAW_3_SUPPORTER, 2),
        (MAKUHITA, 1),
        (others, 4),
        (PSYCHIC, 49),
    ];
    let deck = super::inert::contents(&list);
    let hand = [
        MAKUHITA,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    your_turn_1_going_second(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC)
}

/// The groups of the line's first draw: each entry's groups, and those that reach no way.
fn first_draws_groups(step: &LineStep) -> u32 {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => first_draws_groups(next),
        LineStep::Options { options, .. } => first_draws_groups(&options[0].line),
        LineStep::Chance { outcomes, no_way, .. } => {
            outcomes.iter().map(|o| o.groups.unwrap_or(1)).sum::<u32>()
                + no_way.as_ref().map_or(0, |n| n.count)
        }
        LineStep::End { .. } => panic!("no draw"),
    }
}

#[test]
fn a_supporters_filter_once_the_turns_supporter_is_played_no_longer_tracks_its_cards() {
    // Draw 4 is the turn's Supporter: during its draw the Energy Draw 3 Supporters can't be
    // played, so their Basic Fighting Energy filter reads nothing, and the draw splits as it
    // does with Blank Items in place of the Fighting Energy (harmless once no shuffle is to
    // come). Not Psychic Energy: the hand's go back into the deck before the first deck search,
    // so they are told apart as seen cards.
    let goal = in_hand(RIOLU, 1);
    let mut groups = Vec::new();
    for others in [FIGHTING, BLANK_ITEM] {
        let s = draw_4_with_energy_draw_3_supporters_in_the_deck(others);
        let reference = reference(&s, &goal);
        let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        eprintln!(
            "{others}: rules {odds}, reference {reference}, groups {}",
            first_draws_groups(&tree.root)
        );
        assert!(
            close(odds, reference),
            "{others}: {odds} vs the reference's {reference}"
        );
        groups.push(first_draws_groups(&tree.root));
    }
    assert_eq!(groups[0], groups[1]);
}
