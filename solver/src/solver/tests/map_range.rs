//! The answer is a range (ticket M6c 08, ADR 0011, `docs/solver.md`, "The map of ways"): the
//! floor counts each draw group not valued for nothing, the ceiling for the most it could give;
//! one ranking values the groups by the chance of reaching them times the gap there; it stops
//! at the width or the position budget and says which, with what it left out. Every board of
//! the earlier tickets, run to the end, has its floor and ceiling meet (`map_active::checked`).
//!
//! The cards, from their text (see also `map_draws.rs`): Gwynn: "Discard up to 2 Pokémon that
//! don't have a Rule Box from your hand, and draw 3 cards for each card you discarded in this
//! way." Enriching Energy: "When you attach this card from your hand to a Pokémon, draw 4
//! cards." Draw 2 Pokémon (test-only), Basic: "Once during your turn, you may draw 2 cards."
//! Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon." Makuhita, Retreat Cost
//! 2, can't retreat with no Energy; Riolu Benched.

use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::line_rules::question;
use super::map_active::{checked, played};
use super::map_draws::{ENRICHING_ENERGY, GWYNN, makuhita_stuck};
use super::*;
use crate::cards::testing::{BLANK_ITEM, DRAW_2_POKEMON, in_hand as hand_cards};
use crate::engine::{Command, Outcome, Pause, Session};
use crate::solver::map::{Limits, MapAnswer, Stop, map_answer_with};
use crate::solver::{Place, Question, Thinning};

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn range(s: &Session, width: f64, max_positions: u64) -> MapAnswer {
    let record = s.record();
    let goal = riolu_active();
    map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(record, &goal)
        },
        Limits { width, max_positions },
    )
    .unwrap()
}

fn reference(s: &Session) -> f64 {
    odds_at(s.record(), s.record().main_line_end(), &riolu_active())
}

/// The reference's odds inside the range.
fn inside(answer: &MapAnswer, reference: f64) {
    assert!(
        answer.floor <= reference + 1e-9 && reference <= answer.ceiling + 1e-9,
        "{reference} outside {}..{}\n{}",
        answer.floor,
        answer.ceiling,
        answer.dump
    );
}

/// Enriching Energy attached draws 4 of the 52 unseen cards (prizes face down); 2 Switch and
/// a Draw 2 Pokémon among them: a Draw 2 Pokémon drawn is benched and draws 2 more. Some
/// dozens of draw groups over two chance steps.
fn enriching_energy_board() -> Session<'static> {
    makuhita_stuck(
        &[
            (ENRICHING_ENERGY, 1),
            (SWITCH, 2),
            (DRAW_2_POKEMON, 1),
            (BLANK_ITEM, 5),
        ],
        &[ENRICHING_ENERGY, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    )
}

#[test]
fn the_likelier_group_is_valued_first() {
    // Gwynn discards the one Hariyama and draws 3 of the 52 unseen cards, one of them Switch:
    // two groups, "Switch drawn" (3/52, worth 100%: Switch is played) and the other cards
    // (49/52, worth 0%: no way is left). The other cards come last in the chance's order, so
    // only the ranking puts them first.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 1), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let drawn = 3.0 / 52.0;
    let full = checked(&s, &riolu_active());
    assert!((full.floor - drawn).abs() < 1e-12, "{}", full.dump);
    // The map read once, no group valued: 0% to 100%, both groups left out.
    let none = range(&s, 0.0, 0);
    assert_eq!(none.stop, Stop::Budget);
    assert_eq!((none.floor, none.ceiling), (0.0, 1.0), "{}", none.dump);
    assert_eq!(none.left_out.len(), 1);
    assert_eq!(none.left_out[0].line, "Gwynn");
    assert_eq!(none.left_out[0].groups, 2);
    // One group more: the likelier one, worth nothing, so the ceiling falls to the other's
    // chance and only it is left out.
    let one = range(&s, 0.0, none.positions + 1);
    assert_eq!(one.stop, Stop::Budget);
    assert_eq!(one.floor, 0.0, "{}", one.dump);
    assert!((one.ceiling - drawn).abs() < 1e-12, "{}", one.dump);
    assert_eq!(one.left_out.len(), 1);
    assert_eq!(one.left_out[0].groups, 1);
    assert!((one.left_out[0].chance - drawn).abs() < 1e-12);
    assert!(
        one.dump.contains("STOPPED  at the position budget"),
        "{}",
        one.dump
    );
    assert!(one.dump.contains("LEFT OUT  Gwynn: 1 groups"), "{}", one.dump);
    inside(&one, reference(&s));
}

#[test]
fn a_board_stopped_early_holds_the_reference_inside_its_range() {
    let s = enriching_energy_board();
    let reference = reference(&s);
    let full = checked(&s, &riolu_active());
    assert!((full.floor - reference).abs() < 1e-9, "{}", full.dump);
    // A small budget: stopped there, the reference inside.
    let small = range(&s, 0.0, 20);
    assert_eq!(small.stop, Stop::Budget);
    assert!(small.ceiling > small.floor);
    assert!(!small.left_out.is_empty());
    inside(&small, reference);
    // The width of 1 point: stopped narrower than it, before the end, the reference inside.
    let narrow = range(&s, 0.01, u64::MAX);
    assert_eq!(narrow.stop, Stop::Width, "{}", narrow.dump);
    assert!(narrow.ceiling - narrow.floor < 0.01);
    assert!(narrow.positions < full.positions);
    inside(&narrow, reference);
    // A wider width stops in fewer positions.
    let wide = range(&s, 0.05, u64::MAX);
    assert_eq!(wide.stop, Stop::Width);
    assert!(
        wide.positions < narrow.positions,
        "{} vs {}",
        wide.positions,
        narrow.positions
    );
    inside(&wide, reference);
    // The line kept at a stop is a real line: played out, the goal holds at its end.
    assert!(!narrow.line.is_empty());
    let at = played(&s, &narrow);
    let top = *at.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    assert_eq!(at.state().print_of(top), Some(RIOLU));
}

#[test]
fn the_range_only_narrows_as_the_budget_grows() {
    let s = enriching_energy_board();
    let reference = reference(&s);
    let full = range(&s, 0.0, u64::MAX);
    let first = range(&s, 0.0, 0).positions;
    let mut last = (0.0, 1.0);
    for budget in first..=full.positions {
        let at = range(&s, 0.0, budget);
        assert!(
            at.floor >= last.0 - 1e-12,
            "floor fell at {budget}: {} < {}",
            at.floor,
            last.0
        );
        assert!(
            at.ceiling <= last.1 + 1e-12,
            "ceiling rose at {budget}: {} > {}",
            at.ceiling,
            last.1
        );
        inside(&at, reference);
        last = (at.floor, at.ceiling);
    }
    assert!((last.0 - full.floor).abs() < 1e-12 && (last.1 - full.ceiling).abs() < 1e-12);
}

#[test]
fn a_second_pokemon_of_a_print_uses_its_ability_when_the_first_has() {
    // Two Draw 2 Pokémon benched, the first's Draw 2 used (it drew no Switch): the second's is
    // the line, its 2 cards drawn from the unseen ones, 2 Switch among them.
    let mut s = makuhita_stuck(
        &[(DRAW_2_POKEMON, 2), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[DRAW_2_POKEMON, DRAW_2_POKEMON, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    for card in hand_cards(&s, DRAW_2_POKEMON) {
        s.submit(Command::PlayBasic { card }).unwrap();
    }
    let first = s.state().players[0]
        .bench
        .iter()
        .find(|pk| s.state().print_of(pk.stack[0]) == Some(DRAW_2_POKEMON))
        .unwrap()
        .stack[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let (blank, _) = chance
        .outcomes()
        .into_iter()
        .find(|(o, _)| matches!(o, Outcome::Cards(c) if !c.iter().any(|p| p == SWITCH)))
        .unwrap();
    s.call(blank).unwrap();
    let unseen = crate::solver::map::unseen_count(&s, 0);
    let answer = checked(&s, &riolu_active());
    let closed_form = 1.0 - (unseen - 2) as f64 * (unseen - 3) as f64 / (unseen as f64 * (unseen - 1) as f64);
    assert!((answer.floor - closed_form).abs() < 1e-12, "{}", answer.dump);
}
