//! Draws on the map (ticket M6c 07, `docs/solver.md`, "The map of ways"): the goal "X is
//! Active" on small boards where a card the line needs arrives by a draw. A drawing effect is
//! one way to every piece that wants a card in the hand, whatever gives it (a Supporter, an
//! Ability, an attach trigger); the draw's outcomes are the draw groups keyed by the lookup,
//! and at each the map is read again from the goal. Each board is checked three ways
//! (`map_active::checked`): never above the reference search, never below the site's solver at
//! any thinning level, and the dump naming each way of the line.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76) and
//! Pawniard (PR-SV-111), Basic; Hariyama (MEG-73), Stage 1 from Makuhita, no Rule Box;
//! Bisharp (PR-SV-112), Stage 1 from Pawniard. Switch:
//! "Switch your Active Pokémon with 1 of your Benched Pokémon." Gwynn: "Discard up to 2
//! Pokémon that don't have a Rule Box from your hand, and draw 3 cards for each card you
//! discarded in this way." (with exactly one such Pokémon it is discarded with no choice,
//! TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/). Draw 4 Supporter
//! (test-only, Lillie's Determination's shape): "Shuffle your hand into your deck. Then, draw 4
//! cards." Draw 2 Pokémon (test-only), Basic: "Once during your turn, you may draw 2 cards."
//! Enriching Energy: "When you attach this card from your hand to a Pokémon, draw 4 cards."
//! Dunsparce (PRE-79), Basic, Retreat Cost 1; Dudunsparce (PRE-80), Stage 1 from Dunsparce,
//! Run Away Draw: "Once during your turn, you may draw 3 cards. If you drew any cards in this
//! way, shuffle this Pokémon and all attached cards into your deck." Ultra Ball: "You can use
//! this card only if you discard 2 other cards from your hand. Search your deck for a Pokémon,
//! reveal it, and put it into your hand. Then, shuffle your deck." The rulebook: when the
//! Active Pokémon leaves play, its player puts a Benched Pokémon into the Active Spot; the 6
//! Prize cards are face down, unseen until taken, so before the player's first look at their
//! deck a card of their unseen cards is as likely to be prized as any other.

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::{SWITCH, contents};
use super::map_active::{checked, played, ways};
use super::*;
use crate::cards::testing::{
    BLANK_ITEM, DRAW_2_POKEMON, DRAW_4_SUPPORTER, as_you_saw_it, in_hand as hand_cards,
};
use crate::engine::{Command, Session};
use crate::solver::{CardGroup, Place};

pub(super) const GWYNN: &str = "PBL-78";
pub(super) const ENRICHING_ENERGY: &str = "SSP-191";
const DUNSPARCE: &str = "PRE-79";
const DUDUNSPARCE: &str = "PRE-80";
const PAWNIARD: &str = "PR-SV-111";
const PSYCHIC: &str = "MEE-5";
/// Stage 1, evolves from Pawniard.
const BISHARP: &str = "PR-SV-112";

fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// The chance that `n` cards drawn from `pool` hold at least one of `k`.
fn at_least_one(pool: u32, k: u32, n: u32) -> f64 {
    1.0 - choose(pool - k, n) / choose(pool, n)
}

fn assert_odds(answer: &crate::solver::map::MapAnswer, closed_form: f64) {
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
}

fn active_is(s: &Session, prints: &[&str]) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top).is_some_and(|p| prints.contains(&p))
}

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

/// Going second at your first turn, as you saw it (no prize known): Makuhita Active with no
/// Energy (it can't retreat), Riolu Benched, `hand` in the hand, the turn's draw `draw`; the
/// decklist `list` and Riolu, Makuhita, the rest Hariyama. 52 cards unseen.
pub(super) fn makuhita_stuck(
    list: &[(&'static str, u32)],
    hand: &[&'static str],
    draw: &'static str,
) -> Session<'static> {
    let mut all = vec![(MAKUHITA, 1), (RIOLU, 1)];
    all.extend_from_slice(list);
    let mut opening = vec![MAKUHITA, RIOLU];
    opening.extend_from_slice(hand);
    assert_eq!(opening.len(), 7);
    let s = your_turn_1_going_second(decklist(&all), &opening, 1, &[HARIYAMA; 6], draw);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_supporter_that_draws_3_with_2_switch_in_the_deck() {
    // Gwynn discards the one Hariyama in the hand and draws 3. The 2 Switch are among the 52
    // unseen cards, prizes face down: the 3 drawn are any 3 of the 52, as likely as any other.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 2), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 3));
    assert_eq!(ways(&answer), ["Gwynn", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
    // The draw is one way to the piece Switch in the hand, with nothing grown under it.
    assert!(answer.dump.contains("Gwynn (a draw) → p"), "{}", answer.dump);
    assert!(
        answer.dump.contains("past a chance step, the map read again"),
        "{}",
        answer.dump
    );
}

#[test]
fn a_supporter_that_shuffles_the_hand_back_and_draws_4() {
    // Draw 4 Supporter shuffles the hand's 5 other cards (Bisharp, which nothing in play
    // evolves into, so none can be played first) into the deck: the 46 cards of the deck and
    // the 6 prizes, face down, hold the 2 Switch; then it draws 4 of the 51.
    let s = makuhita_stuck(
        &[(DRAW_4_SUPPORTER, 1), (SWITCH, 2), (BISHARP, 5)],
        &[DRAW_4_SUPPORTER, BISHARP, BISHARP, BISHARP, BISHARP],
        BISHARP,
    );
    let answer = checked(&s, &riolu_active());
    // j of the 2 Switch in the deck (the rest prized), then at least one in the 4 drawn.
    let closed_form: f64 = (0..=2)
        .map(|j| choose(2, j) * choose(50, 46 - j) / choose(52, 46) * at_least_one(51, j, 4))
        .sum();
    assert_odds(&answer, closed_form);
    assert_eq!(ways(&answer), ["Draw 4 Supporter", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

#[test]
fn an_ability_that_draws_2() {
    // Draw 2 Pokémon benched from the hand, then its Ability draws 2 of the 52.
    let s = makuhita_stuck(
        &[(DRAW_2_POKEMON, 1), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[DRAW_2_POKEMON, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 2));
    assert_eq!(ways(&answer), ["bench", "Draw 2 Pokémon's Draw 2", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

#[test]
fn an_attach_trigger_that_draws_4() {
    // Enriching Energy attached from the hand (the turn's attachment) draws 4 of the 52. One
    // Colorless Energy doesn't pay Makuhita's Retreat Cost of 2.
    let s = makuhita_stuck(
        &[(ENRICHING_ENERGY, 1), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[ENRICHING_ENERGY, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 4));
    assert_eq!(ways(&answer)[1..], ["Switch"]);
    assert!(answer.line[0].way.contains("Enriching Energy") || answer.line[0].way == "attach an Energy");
    assert!(
        answer.dump.contains("Enriching Energy (a draw) → p"),
        "{}",
        answer.dump
    );
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

/// Going first, your turn 2, as you saw it: two Dunsparce in play since your first turn and
/// Riolu Benched; the turn's retreat used (Dunsparce's Retreat Cost is 0) to move the other
/// Dunsparce up, so the Active can't leave the Active Spot by the retreat. With `evolved`,
/// Dudunsparce from the hand evolved the Active this turn. `hand` (4 cards) in the hand
/// besides, and both turns' draws, Psychic Energy.
fn dunsparce_active(evolved: bool, list: &[(&'static str, u32)], hand: &[&'static str]) -> Session<'static> {
    let mut all = vec![(DUNSPARCE, 2), (RIOLU, 1), (PSYCHIC, 6)];
    all.extend_from_slice(list);
    let mut opening = vec![DUNSPARCE, DUNSPARCE, RIOLU];
    opening.extend_from_slice(hand);
    assert_eq!(opening.len(), 7);
    let used: u32 = all.iter().map(|(_, n)| n).sum();
    all.push((HARIYAMA, 60 - used));
    let mut s = your_turn_1(contents(&all), &opening, 2, &[HARIYAMA; 6], PSYCHIC);
    next_turn(&mut s, PSYCHIC);
    let to = s.state().players[0].bench[0].stack[0];
    assert_eq!(s.state().print_of(to), Some(DUNSPARCE));
    s.submit(Command::Retreat { to }).unwrap();
    if evolved {
        let card = hand_cards(&s, DUDUNSPARCE)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
    }
    as_you_saw_it(&s, 0)
}

#[test]
fn run_away_draw_by_an_active_dudunsparce_promotes_x_from_the_bench() {
    // Run Away Draw draws 3 and shuffles Dudunsparce into the deck: the Active Spot is empty,
    // and a Benched Pokémon is promoted whatever was drawn: Riolu, the one the way takes from.
    // The draw is still a chance step the engine makes.
    let s = dunsparce_active(
        true,
        &[(DUDUNSPARCE, 1), (BLANK_ITEM, 3)],
        &[DUDUNSPARCE, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
    );
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Dudunsparce's Run Away Draw"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
    // The rulebook's promotion is a move of the Ability's entry: a Benched Pokémon to the
    // Active Spot, once Dudunsparce leaves it.
    assert!(
        answer
            .dump
            .contains("moves Active Spot → deck; Bench → Active Spot"),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains("Dudunsparce in the Active Spot: holds"),
        "{}",
        answer.dump
    );
}

#[test]
fn dudunsparce_drawn_evolved_and_its_run_away_draw_used() {
    // Gwynn discards the one Hariyama and draws 3 of the unseen cards: the one Dudunsparce is
    // among them with chance 3/U. Then the Active Dunsparce evolves and Run Away Draw promotes
    // Riolu.
    let s = dunsparce_active(
        false,
        &[(DUDUNSPARCE, 1), (GWYNN, 1), (BLANK_ITEM, 2)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM],
    );
    let unseen: u32 = crate::solver::map::unseen_count(&s, 0);
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(unseen, 1, 3));
    assert_eq!(ways(&answer), ["Gwynn", "evolve", "Dudunsparce's Run Away Draw"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

fn riolu_or_pawniard_active() -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec!["Riolu".into(), "Pawniard".into()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    }
}

/// Going second at your first turn, as you saw it: Makuhita Active (it can't retreat) and
/// `bench` Makuhita Benched, `hand` in the hand with the turn's draw, Draw 4 Supporter. One
/// Riolu and one Pawniard in the deck, the rest Hariyama.
fn conflict(bench: usize, hand: &[&'static str]) -> Session<'static> {
    let list = [
        (MAKUHITA, 1 + bench as u32),
        (RIOLU, 1),
        (PAWNIARD, 1),
        (ULTRA_BALL, 1),
        (SWITCH, 1),
        (DRAW_4_SUPPORTER, 1),
        (BLANK_ITEM, 3),
    ];
    let mut opening = vec![MAKUHITA; 1 + bench];
    opening.extend_from_slice(hand);
    assert_eq!(opening.len(), 7);
    let s = your_turn_1_going_second(decklist(&list), &opening, bench, &[HARIYAMA; 6], DRAW_4_SUPPORTER);
    as_you_saw_it(&s, 0)
}

#[test]
fn two_ways_that_conflict_over_the_switch_are_each_valued_and_the_better_kept() {
    // Ultra Ball (a search for Riolu or Pawniard, then bench it and Switch) and Draw 4 Supporter
    // (which shuffles the Switch back) conflict: each moves away what the other needs.
    //
    // With Blank Items to discard, Ultra Ball keeps the Switch: it finds one of the two
    // unless both are prized (C(6,2) / C(52,2)), and wins.
    let s = conflict(1, &[ULTRA_BALL, SWITCH, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM]);
    let answer = checked(&s, &riolu_or_pawniard_active());
    assert_odds(&answer, 1.0 - choose(6, 2) / choose(52, 2));
    assert_eq!(ways(&answer), ["Ultra Ball", "bench", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU, PAWNIARD]));
    assert!(answer.dump.contains("by w"), "{}", answer.dump);
    assert!(answer.dump.contains("Draw 4 Supporter"), "{}", answer.dump);
    //
    // With only Ultra Ball and the Switch besides it, Ultra Ball must discard the Switch and
    // Draw 4 Supporter: what it finds can't be moved up, so the draw wins.
    let s = conflict(4, &[ULTRA_BALL, SWITCH]);
    let answer = checked(&s, &riolu_or_pawniard_active());
    assert!(answer.floor > 0.0, "{}", answer.dump);
    assert_eq!(ways(&answer)[0], "Draw 4 Supporter", "{}", answer.dump);
    assert!(
        answer.dump.contains("by w") && answer.dump.contains("Ultra Ball"),
        "{}",
        answer.dump
    );
}
