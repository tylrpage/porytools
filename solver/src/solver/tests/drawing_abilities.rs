//! Rule 5, a drawing Ability (ticket M6a 05, `docs/solver.md`, "The line rules"): any
//! activated Ability whose script draws, usable now, then its draw groups; chained draws to any
//! depth. Expected odds are from the card text, worked by hand (closed forms over the deck as
//! the player knows it), and the reference search.

use super::inert::{LUNATONE, MEOWTH_EX, SOLROCK, contents, play_first};
use super::line_rules::answer;
use super::line_rules::{chances, option_words};
use super::*;
use crate::engine::Outcome;
use crate::engine::Session;
use crate::solver::{GoalAnswer, GroupCards, LineStep, OptionPlay};

const PSYCHIC: &str = "MEE-5";

/// Going second, after a Poké Pad that found nothing (the prizes a Riolu and 5 Psychic
/// Energy): Lunatone Active, Solrock on the Bench, a Basic Fighting Energy and 3 Psychic
/// Energy in hand, and no Supporter anywhere. The deck: 2 Riolu, 3 Basic Fighting Energy, 41
/// Psychic Energy (46 cards).
pub(super) fn lunar_cycle_and_no_supporter() -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 50),
    ]);
    let hand = [LUNATONE, SOLROCK, POKE_PAD, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn with_no_supporter_lunar_cycle_is_used_and_its_draw_valued() {
    // "Riolu in hand": no search, no Supporter. Lunar Cycle discards the Basic Fighting Energy
    // and draws 3 of 46 with 2 Riolu: 1 − C(44,3)/C(46,3) = 1 − (43·42)/(46·45).
    let closed_form = 1.0 - (43.0 * 42.0) / (46.0 * 45.0);
    let s = lunar_cycle_and_no_supporter();
    assert_eq!(s.state().players[0].deck.size(), 46);
    let GoalAnswer::Odds { odds, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

/// Going second, after a Poké Pad that found nothing (the prizes a Riolu and 5 Psychic
/// Energy): Lunatone Active, Solrock on the Bench, the test-only Draw 4 Supporter and 4
/// Psychic Energy in hand. A small deck: 2 Riolu, 4 Basic Fighting Energy and 5 Psychic Energy
/// (11 cards). With no Basic Fighting Energy in hand, Lunar Cycle can't come before the
/// Supporter's shuffle (that line is out of scope, a missed line: with the Energy in hand the
/// reference uses Lunar Cycle first).
fn draw_4_then_lunar_cycle() -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 14),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn a_supporters_draw_then_lunar_cycle_matches_the_reference_search() {
    let s = draw_4_then_lunar_cycle();
    assert_eq!(s.state().players[0].deck.size(), 11);
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let record = s.record().clone();
        let started = std::time::Instant::now();
        let reference =
            number(odds(cards(), &record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap());
        eprintln!("reference: {reference} in {:?}", started.elapsed());
        let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        assert!(
            close(odds, reference),
            "{goal:?}: {odds} vs the reference's {reference}"
        );
    }
}

#[test]
fn a_test_only_pokemon_whose_ability_draws_2_is_used_with_no_change_to_the_rules() {
    // "Riolu in hand", as `lunar_cycle_and_no_supporter` with the test-only Draw 2 Pokémon
    // Active for Lunatone (its Ability: "Once during your turn, you may draw 2 cards"): 46
    // cards with 2 Riolu, 1 − C(44,2)/C(46,2) = 1 − (44·43)/(46·45).
    let closed_form = 1.0 - (44.0 * 43.0) / (46.0 * 45.0);
    let deck = contents(&[
        (DRAW_2_POKEMON, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 50),
    ]);
    let hand = [
        DRAW_2_POKEMON,
        SOLROCK,
        POKE_PAD,
        FIGHTING,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let GoalAnswer::Odds { odds, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn a_lunatone_in_hand_is_benched_then_its_lunar_cycle_used() {
    // "Riolu in hand", as `lunar_cycle_and_no_supporter` with Solrock Active and Lunatone
    // still in hand: benched, its Lunar Cycle draws 3 of the same 46 cards.
    let closed_form = 1.0 - (43.0 * 42.0) / (46.0 * 45.0);
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 50),
    ]);
    let hand = [SOLROCK, LUNATONE, POKE_PAD, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let GoalAnswer::Odds { odds, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn a_lunatone_drawn_by_the_supporter_is_benched_and_its_lunar_cycle_used() {
    // Solrock Active, the test-only Draw 4 Supporter and 4 Psychic Energy in hand; a small deck
    // of Lunatone, 2 Riolu, 4 Basic Fighting Energy and 4 Psychic Energy. When Draw 4 draws
    // Lunatone and an Energy but no Riolu, the line benches Lunatone and uses Lunar Cycle.
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 14),
    ]);
    let hand = [
        SOLROCK,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 11);
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let record = s.record().clone();
        let reference =
            number(odds(cards(), &record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap());
        let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        assert!(
            close(odds, reference),
            "{goal:?}: {odds} vs the reference's {reference}"
        );
    }
}

/// The number of chance steps in the line tree, each checked to have its groups' chances sum
/// to 1.
fn chance_steps_summing_to_1(step: &LineStep) -> usize {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => chance_steps_summing_to_1(next),
        LineStep::Chance { outcomes, .. } => {
            assert!(
                close(chances(step), 1.0),
                "the groups' chances sum to {}",
                chances(step)
            );
            1 + outcomes
                .iter()
                .filter_map(|o| o.next.as_deref())
                .map(chance_steps_summing_to_1)
                .sum::<usize>()
        }
        LineStep::Options { options, .. } => options.iter().map(|o| chance_steps_summing_to_1(&o.line)).sum(),
        LineStep::End { .. } => 0,
    }
}

/// The most chance steps on one path of the line tree.
fn deepest_chain(step: &LineStep) -> usize {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => deepest_chain(next),
        LineStep::Chance { outcomes, .. } => {
            1 + outcomes
                .iter()
                .filter_map(|o| o.next.as_deref())
                .map(deepest_chain)
                .max()
                .unwrap_or(0)
        }
        LineStep::Options { options, .. } => {
            options.iter().map(|o| deepest_chain(&o.line)).max().unwrap_or(0)
        }
        LineStep::End { .. } => 0,
    }
}

#[test]
fn a_chain_of_three_draws_matches_the_reference_search() {
    // Lunatone Active, Solrock and the test-only Draw 2 Pokémon on the Bench, the Draw 4
    // Supporter and 3 Psychic Energy in hand; a small deck of 2 Riolu, 3 Basic Fighting Energy
    // and 6 Psychic Energy. The Supporter draws 4, then Lunar Cycle (an Energy drawn) and Draw
    // 2, in the order the numbers pick.
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (DRAW_2_POKEMON, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (FIGHTING, 3),
        (PSYCHIC, 14),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        DRAW_2_POKEMON,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 2, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 11);
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let record = s.record().clone();
        let reference =
            number(odds(cards(), &record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap());
        let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        assert!(
            close(odds, reference),
            "{goal:?}: {odds} vs the reference's {reference}"
        );
        assert!(chance_steps_summing_to_1(&tree.root) > 0);
        assert_eq!(deepest_chain(&tree.root), 3, "{goal:?}");
    }
}

#[test]
fn two_drawing_abilities_usable_at_once_are_both_used() {
    // "2 Riolu in hand", as `lunar_cycle_and_no_supporter` with the test-only Draw 2 Pokémon on
    // the Bench too: Lunar Cycle and Draw 2 both usable, in either order 5 cards of the 46,
    // with 2 Riolu: C(44,3)/C(46,5).
    let closed_form = (44.0 * 43.0 * 42.0 / 6.0) / (46.0 * 45.0 * 44.0 * 43.0 * 42.0 / 120.0);
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (DRAW_2_POKEMON, 1),
        (POKE_PAD, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 49),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        DRAW_2_POKEMON,
        POKE_PAD,
        FIGHTING,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 2, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 46);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &in_hand(RIOLU, 2)) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    assert_eq!(deepest_chain(&tree.root), 2);
}

#[test]
fn after_the_first_search_unnamed_prizes_count_as_in_the_deck() {
    // `lunar_cycle_and_no_supporter` as a Live import holds it: the Poké Pad's look at the deck
    // kept no contents and no prize named. The player knew their prizes, so the line rules
    // answer, counting the 6 unnamed prizes as in the deck (owner, 2026-11-30): Lunar Cycle
    // draws 3 of 52 with 3 Riolu, 1 − C(49,3)/C(52,3).
    let closed_form = 1.0 - (49.0 * 48.0 * 47.0) / (52.0 * 51.0 * 50.0);
    let s = crate::cards::testing::as_a_log_saw_it(&lunar_cycle_and_no_supporter(), 0);
    assert_eq!(s.state().players[0].deck.contents, None);
    let GoalAnswer::Odds { odds, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn of_two_drawing_abilities_competing_for_one_energy_the_better_order_is_kept() {
    // "Riolu in hand". Lunar Cycle (draw 3) and the test-only Energy Draw 2 Pokémon (discard a
    // Basic Fighting Energy: draw 2) both need the one Basic Fighting Energy in hand; the
    // second is usable only if the first draws another. 46 cards: 2 Riolu, 3 Basic Fighting
    // Energy, 41 others. Lunar Cycle first:
    //   P(Riolu in 3 of 46) + P(no Riolu, an Energy in 3) · P(Riolu in 2 of 43) ≈ 14.3%;
    // Energy Draw 2 first:
    //   P(Riolu in 2 of 46) + P(no Riolu, an Energy in 2) · P(Riolu in 3 of 44) ≈ 10.2%.
    let first = |k1: u64, k2: u64| {
        let c = |n: u64, k: u64| (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64);
        let miss = c(44, k1) / c(46, k1);
        let miss_no_energy = c(41, k1) / c(46, k1);
        let then = 1.0 - c(44 - k1, k2) / c(46 - k1, k2);
        (1.0 - miss) + (miss - miss_no_energy) * then
    };
    let (lunar_cycle_first, draw_2_first) = (first(3, 2), first(2, 3));
    assert!(lunar_cycle_first > draw_2_first + 0.03);
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (ENERGY_DRAW_2_POKEMON, 1),
        (POKE_PAD, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 49),
    ]);
    // Energy Draw 2 Pokémon Active, so it is the first option the rules list: Lunar Cycle first
    // must win by its value.
    let hand = [
        ENERGY_DRAW_2_POKEMON,
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        FIGHTING,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 2, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 46);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    assert!(
        close(odds, lunar_cycle_first),
        "{odds} vs {lunar_cycle_first} (the other order {draw_2_first})"
    );
    // Both orders are options with their odds, Lunar Cycle first.
    let LineStep::Options { options, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let named: Vec<_> = options.iter().map(option_words).collect();
    assert_eq!(named.len(), 2, "{named:?}");
    assert_eq!(
        (named[0].0, named[0].1),
        (OptionPlay::UseAbility, LUNATONE),
        "{named:?}"
    );
    assert!(close(named[0].2, lunar_cycle_first), "{named:?}");
    assert_eq!(
        (named[1].0, named[1].1),
        (OptionPlay::UseAbility, ENERGY_DRAW_2_POKEMON),
        "{named:?}"
    );
    assert!(close(named[1].2, draw_2_first), "{named:?}");
}

const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon

/// Going second, after a Poké Pad that found nothing (the prizes 6 Psychic Energy): Lunatone
/// Active, Solrock on the Bench, a Basic Fighting Energy, `search` and 2 Psychic Energy in
/// hand. A small deck of `cards` and 8 Psychic Energy (10 cards), no Basic Fighting Energy.
fn lunar_cycle_and(search: &str, cards: [&str; 2]) -> Session<'static> {
    let mut list = vec![
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (FIGHTING, 1),
        (PSYCHIC, 17),
    ];
    for card in std::iter::once(search).chain(cards) {
        match list.iter_mut().find(|(p, _)| *p == card) {
            Some(entry) => entry.1 += 1,
            None => list.push((card, 1)),
        }
    }
    let deck = contents(&list);
    let hand = [LUNATONE, SOLROCK, POKE_PAD, FIGHTING, search, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 10);
    s
}

/// The answer's odds and its first command, checked equal to `closed_form` and the reference
/// search.
fn first_play(s: &Session<'static>, goal: &Goal, closed_form: f64) -> crate::engine::Command {
    let record = s.record().clone();
    let reference = number(odds(cards(), &record, record.main_line_end(), goal, Horizon::ThisTurn).unwrap());
    let GoalAnswer::Odds { odds, tree, .. } = answer(s, goal) else {
        panic!("already true");
    };
    assert!(
        close(reference, closed_form),
        "the reference's {reference} vs {closed_form}"
    );
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    let LineStep::Command { command, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    command.clone()
}

#[test]
fn when_the_search_finds_every_card_still_short_the_line_draws_first() {
    // "Riolu and Makuhita", Fighting Gong in hand (it finds either), 1 of each in the 10 cards.
    // Lunar Cycle first, then Fighting Gong takes the one not drawn: 1 − C(8,3)/C(10,3) = 8/15
    // (Fighting Gong first: 3/9).
    let s = lunar_cycle_and(FIGHTING_GONG, [RIOLU, MAKUHITA]);
    let goal = super::small_boards::all_in_hand(&["Riolu", "Makuhita"]);
    let command = first_play(&s, &goal, 8.0 / 15.0);
    assert!(
        matches!(command, crate::engine::Command::UseAbility { .. }),
        "{command:?}"
    );
}

#[test]
fn when_the_search_finds_nothing_that_helps_it_thins_the_deck_before_the_draw() {
    // "Ultra Ball in hand", a second Poké Pad in hand: it finds a Makuhita, no goal card or out.
    // Played first it takes a Makuhita out of the 10 cards, so Lunar Cycle draws 3 of 9: 1/3
    // (without it 3/10).
    let s = lunar_cycle_and(POKE_PAD, [ULTRA_BALL, MAKUHITA]);
    let command = first_play(&s, &in_hand(ULTRA_BALL, 1), 1.0 / 3.0);
    let crate::engine::Command::PlayCard { card } = command else {
        panic!("{command:?}");
    };
    assert_eq!(s.state().print_of(card), Some(POKE_PAD));
}

#[test]
fn when_another_card_still_short_has_no_search_the_search_goes_first() {
    // "Riolu and Ultra Ball", Fighting Gong in hand: it finds Riolu, nothing finds Ultra Ball.
    // Fighting Gong first takes Riolu, then Lunar Cycle draws 3 of 9 for Ultra Ball: 1/3 (the
    // draw first: 3/10).
    let s = lunar_cycle_and(FIGHTING_GONG, [RIOLU, ULTRA_BALL]);
    let goal = super::small_boards::all_in_hand(&["Riolu", "Ultra Ball"]);
    let command = first_play(&s, &goal, 1.0 / 3.0);
    let crate::engine::Command::PlayCard { card } = command else {
        panic!("{command:?}");
    };
    assert_eq!(s.state().print_of(card), Some(FIGHTING_GONG));
}

#[test]
fn a_search_that_finds_only_a_spare_needed_card_thins_the_deck_before_the_draw() {
    // "Hariyama in hand" on the kept board "Lunar Cycle after Fighting Gong" (ticket M6a 12):
    // Fighting Gong finds only Basic Fighting Energy, which Lunar Cycle needs, but the hand's
    // one Energy already pays the only Lunar Cycle this turn. Fighting Gong first takes one
    // out, then Lunar Cycle draws 3 of 4: the reference's kept odds.
    let board = "Lunar Cycle after Fighting Gong";
    let kept = super::small_boards::kept_odds(board, &["Hariyama"]);
    let s = (super::small_boards::board(board).build)();
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &in_hand(HARIYAMA, 1)) else {
        panic!("already true");
    };
    assert!(close(odds, kept), "{odds} vs the kept {kept}");
    let LineStep::Command {
        command: crate::engine::Command::PlayCard { card },
        ..
    } = &tree.root
    else {
        panic!("{:?}", tree.root);
    };
    assert_eq!(s.state().print_of(*card), Some(FIGHTING_GONG));
}

/// As the kept board "Lunar Cycle after Fighting Gong" with `fighting` Basic Fighting Energy in
/// the hand (the rest Mega Lucario ex, which can't be played): Solrock and Lunatone in play,
/// Fighting Gong in hand, 5 cards in the deck.
fn lunar_cycle_after_fighting_gong_with(fighting: usize) -> Session<'static> {
    let deck = contents(&[
        (SOLROCK, 1),
        (LUNATONE, 2),
        (FIGHTING_GONG, 1),
        (FIGHTING, 3),
        (MEGA_LUCARIO_EX, 9),
        (HARIYAMA, 3),
    ]);
    let mut hand = vec![SOLROCK, LUNATONE, FIGHTING_GONG];
    hand.extend(std::iter::repeat_n(FIGHTING, fighting));
    hand.resize(7, MEGA_LUCARIO_EX);
    let prizes = [
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        HARIYAMA,
        FIGHTING,
    ];
    your_turn_1_going_second(deck, &hand, 1, &prizes, MEGA_LUCARIO_EX)
}

/// The reference search's odds.
fn reference(s: &Session<'static>, goal: &Goal) -> f64 {
    let record = s.record();
    number(odds(cards(), record, record.main_line_end(), goal, Horizon::ThisTurn).unwrap())
}

/// The line rules' odds and the reference search's, checked equal.
pub(super) fn equal_to_the_reference(s: &Session<'static>, goal: &Goal) -> GoalAnswer {
    let reference = reference(s, goal);
    let answer = answer(s, goal);
    let GoalAnswer::Odds { odds, .. } = &answer else {
        panic!("already true");
    };
    assert!(close(*odds, reference), "{odds} vs the reference's {reference}");
    answer
}

#[test]
fn with_no_energy_in_hand_fighting_gong_takes_the_energy_lunar_cycle_needs() {
    // "Hariyama in hand" with no Basic Fighting Energy in the hand (ticket M6a 16, the missed
    // line of 12): Lunar Cycle can't be used without the Energy, so rule 2 searches for it
    // first. Fighting Gong takes it, then Lunar Cycle draws: the reference's odds.
    let s = lunar_cycle_after_fighting_gong_with(0);
    let GoalAnswer::Odds { tree, .. } = equal_to_the_reference(&s, &in_hand(HARIYAMA, 1)) else {
        unreachable!()
    };
    let LineStep::Command {
        command: crate::engine::Command::PlayCard { card },
        ..
    } = &tree.root
    else {
        panic!("{:?}", tree.root);
    };
    assert_eq!(s.state().print_of(*card), Some(FIGHTING_GONG));
}

/// Going second: Energy Draw 2 Pokémon Active, Lunatone and Solrock on the Bench (two drawing
/// Abilities that each discard a Basic Fighting Energy), Fighting Gong and `fighting` Basic
/// Fighting Energy in hand, the rest Mega Lucario ex. 5 cards in the deck.
fn two_energy_draws_with(fighting: usize) -> Session<'static> {
    let deck = contents(&[
        (ENERGY_DRAW_2_POKEMON, 1),
        (LUNATONE, 1),
        (SOLROCK, 1),
        (FIGHTING_GONG, 1),
        (FIGHTING, 4),
        (MEGA_LUCARIO_EX, 8),
        (HARIYAMA, 3),
    ]);
    let mut hand = vec![ENERGY_DRAW_2_POKEMON, LUNATONE, SOLROCK, FIGHTING_GONG];
    hand.extend(std::iter::repeat_n(FIGHTING, fighting));
    hand.resize(7, MEGA_LUCARIO_EX);
    let prizes = [
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        HARIYAMA,
        FIGHTING,
    ];
    let s = your_turn_1_going_second(deck, &hand, 2, &prizes, MEGA_LUCARIO_EX);
    assert_eq!(s.state().players[0].deck.size(), 5);
    s
}

#[test]
fn with_one_energy_for_two_drawing_abilities_the_draw_first_and_the_search_first_are_both_options() {
    // "Hariyama in hand": the one Energy in hand pays for one of the two Abilities, not both
    // (ticket M6a 16). Fighting Gong taking the second Energy first and an Ability first are
    // both options, valued; the best is the reference's.
    let s = two_energy_draws_with(1);
    let GoalAnswer::Odds { tree, .. } = equal_to_the_reference(&s, &in_hand(HARIYAMA, 1)) else {
        unreachable!()
    };
    let LineStep::Options { options, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    assert!(
        options
            .iter()
            .any(|o| o.play == OptionPlay::Play && o.print == FIGHTING_GONG),
        "no Fighting Gong first: {options:?}"
    );
    assert!(
        options.iter().any(|o| o.play == OptionPlay::UseAbility),
        "no Ability first: {options:?}"
    );
}

#[test]
fn with_an_energy_for_each_drawing_ability_a_search_that_finds_only_energy_thins_the_deck() {
    // "Hariyama in hand": two Energy in hand pay for both Abilities, so Fighting Gong is a
    // thin: played first, it takes an Energy out of the deck before the draws.
    let s = two_energy_draws_with(2);
    let GoalAnswer::Odds { tree, .. } = equal_to_the_reference(&s, &in_hand(HARIYAMA, 1)) else {
        unreachable!()
    };
    let LineStep::Command {
        command: crate::engine::Command::PlayCard { card },
        ..
    } = &tree.root
    else {
        panic!("{:?}", tree.root);
    };
    assert_eq!(s.state().print_of(*card), Some(FIGHTING_GONG));
}

/// Going second, after a Poké Pad that found nothing: Lunatone Active, Solrock on the Bench,
/// Fighting Gong, Ultra Ball and Mega Lucario ex (which can't be played) in hand, no Basic
/// Fighting Energy. The deck (10 cards): a Basic Fighting Energy (Fighting Gong finds it, for
/// Lunar Cycle), Meowth ex (Ultra Ball finds it; its Last-Ditch Catch finds the test-only Draw
/// 4 Supporter), the Draw 4 Supporter, a Blank Item and 6 Mega Lucario ex.
fn a_searching_out_or_a_requirement() -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (FIGHTING_GONG, 1),
        (ULTRA_BALL, 1),
        (MEOWTH_EX, 1),
        (DRAW_4_SUPPORTER, 1),
        (FIGHTING, 2),
        (BLANK_ITEM, 2),
        (POKE_PAD, 1),
        (MEGA_LUCARIO_EX, 13),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        FIGHTING_GONG,
        ULTRA_BALL,
        POKE_PAD,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
    ];
    let prizes = [
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        BLANK_ITEM,
        FIGHTING,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, MEGA_LUCARIO_EX);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 10);
    s
}

#[test]
fn a_search_for_a_searching_out_and_one_for_a_requirement_card_are_both_options() {
    // "Blank Item in hand" (ticket M6a 16): no search finds it. Ultra Ball can take Meowth ex
    // (an out that searches: its Last-Ditch Catch takes the Draw 4 Supporter), Fighting Gong
    // the Energy Lunar Cycle can't be used without. Both are options with their odds, the
    // better (Fighting Gong, the reference's) first.
    let s = a_searching_out_or_a_requirement();
    let GoalAnswer::Odds { tree, .. } = equal_to_the_reference(&s, &in_hand(BLANK_ITEM, 1)) else {
        unreachable!()
    };
    let LineStep::Options { options, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let played: Vec<(OptionPlay, &str)> = options.iter().map(|o| (o.play, o.print.as_str())).collect();
    assert_eq!(
        played,
        [(OptionPlay::Play, FIGHTING_GONG), (OptionPlay::Play, ULTRA_BALL)]
    );
    assert!(
        options[0].odds > options[1].odds && options[1].odds > 0.0,
        "{options:?}"
    );
}

const ENRICHING: &str = "SSP-191"; // Attached from the hand: draw 4 cards
const MAKUHITA: &str = "MEG-72";

/// Going second, after a Poké Pad that found nothing (the prizes a Riolu and 5 Psychic
/// Energy): Makuhita Active, Enriching Energy and 4 Psychic Energy in hand, no Energy attached
/// this turn. The deck: 2 Riolu and 8 Psychic Energy (10 cards).
fn enriching_in_hand() -> Session<'static> {
    let deck = contents(&[
        (MAKUHITA, 1),
        (POKE_PAD, 1),
        (ENRICHING, 1),
        (RIOLU, 3),
        (PSYCHIC, 18),
    ]);
    let hand = [MAKUHITA, POKE_PAD, ENRICHING, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn enriching_energy_in_hand_is_a_draw_out_and_attaching_it_matches_the_reference_search() {
    // Attached from the hand, it draws 4 of the 10 cards with 2 Riolu: at least 1 Riolu is
    // 1 − C(8,4)/C(10,4) = 1 − 70/210; both are C(8,2)/C(10,4) = 28/210.
    let s = enriching_in_hand();
    assert_eq!(s.state().players[0].deck.size(), 10);
    let record = s.record().clone();
    let at = record.main_line_end();
    for (goal, closed_form) in [
        (in_hand(RIOLU, 1), 1.0 - 70.0 / 210.0),
        (in_hand(RIOLU, 2), 28.0 / 210.0),
    ] {
        let reference = number(odds(cards(), &record, at, &goal, Horizon::ThisTurn).unwrap());
        assert!(close(reference, closed_form), "{reference} vs {closed_form}");
        let GoalAnswer::Odds { odds, tree, outs, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        assert!(
            close(odds, reference),
            "{goal:?}: {odds} vs the reference's {reference}"
        );
        let LineStep::Command { command, .. } = &tree.root else {
            panic!("{:?}", tree.root);
        };
        assert!(
            matches!(command, crate::engine::Command::AttachEnergy { .. }),
            "{command:?}"
        );
        let enriching: Vec<_> = outs.outs.iter().filter(|o| o.print == ENRICHING).collect();
        assert_eq!(enriching.len(), 1, "{outs:?}");
        assert_eq!(enriching[0].kind, crate::solver::OutKind::Draw);
        assert_eq!(enriching[0].place, crate::solver::OutPlace::Hand);
    }
}

#[test]
fn a_thin_after_a_draw_equals_the_reference_search() {
    // "Mega Lucario ex in hand" (Poké Pad can't find it: a Rule Box). Lunatone Active, Solrock
    // on the Bench; the Draw 4 Supporter and 4 Psychic Energy in hand; the deck holds a Poké
    // Pad, 2 Mega Lucario ex, 3 Basic Fighting Energy, 2 Psychic Energy and 1 Hariyama, the
    // only card Poké Pad can take. After the Supporter's draw, a hand with Poké Pad and a
    // Basic Fighting Energy thins Hariyama out before Lunar Cycle, unless it drew the Hariyama.
    // Hariyama is thinnable (#81): the draw keeps apart the hands that drew it, since Lunar
    // Cycle's draw is still to come and one card is less than enough (Poké Pad's uses). Counted
    // with the harmless cards, the group was valued by its example hand that can thin: 81.23%
    // to the reference's 80.97%.
    let s = thin_after_a_draw();
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    let record = s.record().clone();
    let reference = number(odds(cards(), &record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap());
    let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}

#[test]
fn a_draw_that_kept_a_thinnable_card_apart_names_it_drawn() {
    // As above: the Supporter's draw keeps apart the hands that drew the Hariyama (#81). Their
    // groups say so ("Basic Fighting Energy, Hariyama drawn" beside "Basic Fighting Energy").
    // In the line tree, entries that differ only by thinnable cards drawn are one when they
    // have the same odds: here a hand that drew the Hariyama can't thin, like one with no Poké
    // Pad, and the hands that thin are told apart by their thinning card.
    let s = thin_after_a_draw();
    let GoalAnswer::Odds { tree, solver, .. } = answer(&s, &in_hand(MEGA_LUCARIO_EX, 1)) else {
        panic!("already true");
    };
    let card = |print: &str, thinnable: bool| GroupCards {
        count: 1,
        prints: vec![print.to_string()],
        search: false,
        one_of: false,
        thinnable,
    };
    let (energy, hariyama) = (card(FIGHTING, false), card(HARIYAMA, true));
    let draw = &solver.draws[0];
    let named: Vec<&Vec<GroupCards>> = draw.groups.iter().map(|g| &g.cards).collect();
    assert!(
        named.contains(&&vec![energy.clone(), hariyama.clone()]),
        "{named:?}"
    );
    assert!(named.contains(&&vec![energy.clone()]), "{named:?}");
    for group in &draw.groups {
        let Outcome::Cards(hand) = &group.example else {
            unreachable!()
        };
        // Named so exactly when the example hand drew it.
        assert_eq!(
            group.cards.contains(&hariyama),
            hand.contains(&HARIYAMA.to_string()),
            "{group:?}"
        );
    }
    let mut step = &tree.root;
    let outcomes = loop {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => step = next,
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { outcomes, .. } => break outcomes,
            LineStep::End { .. } => panic!("{:?}", tree.root),
        }
    };
    let shown: Vec<(Vec<GroupCards>, Option<u32>)> = outcomes
        .iter()
        .map(|o| (o.group.clone().unwrap(), o.thinning))
        .collect();
    assert_eq!(
        shown,
        vec![
            (vec![card(MEGA_LUCARIO_EX, false)], None),
            (vec![energy.clone()], None),
            (vec![energy], Some(1)),
        ]
    );
    assert!(outcomes[2].odds > outcomes[1].odds, "{shown:?}");
    // The merged entry marks no Hariyama: it isn't named.
    assert!(
        outcomes[1]
            .named
            .as_ref()
            .is_some_and(|n| !n.contains(&HARIYAMA.to_string())),
        "{:?}",
        outcomes[1].named
    );
}

/// "Mega Lucario ex in hand" after Poké Pad: the Draw 4 Supporter, then Lunar Cycle, with one
/// Hariyama in a 9-card deck (`a_thin_after_a_draw_equals_the_reference_search`).
fn thin_after_a_draw() -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 2),
        (DRAW_4_SUPPORTER, 1),
        (MEGA_LUCARIO_EX, 2),
        (FIGHTING, 3),
        (PSYCHIC, 12),
        (HARIYAMA, 1),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 9);
    s
}

#[test]
fn two_searches_that_could_each_thin_after_a_draw_are_never_above_the_reference_search() {
    // As above, with Fighting Gong and Makuhita in the deck too: after the Draw 4 Supporter,
    // Poké Pad can thin Hariyama or Makuhita, and Fighting Gong (a Basic Fighting Energy or
    // Basic Fighting Pokémon) Makuhita, or a Basic Fighting Energy once the hand covers Lunar
    // Cycle's. The two filters pass different harmless cards; counted together,
    // 74.71% to the reference's 74.69%. Hariyama (Poké Pad's) and Makuhita (both searches')
    // are two thinnable classes now (#81).
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 2),
        (FIGHTING_GONG, 1),
        (DRAW_4_SUPPORTER, 1),
        (MEGA_LUCARIO_EX, 2),
        (FIGHTING, 3),
        (PSYCHIC, 12),
        (HARIYAMA, 1),
        (MAKUHITA, 1),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 11);
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    let record = s.record().clone();
    let reference = number(odds(cards(), &record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap());
    let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    println!("{odds} vs the reference's {reference}");
    assert!(
        odds <= reference + 1e-9,
        "{odds} above the reference's {reference}"
    );
}
