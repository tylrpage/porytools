//! A drawing effect before the Supporter's shuffle (ticket M6a 11, `docs/solver.md`, "The line
//! rules"): before a shuffle-and-draw Supporter, each drawing Ability usable now is used now
//! or kept for after the Supporter's draw, both valued by their draw groups, the better kept.
//! Expected odds are from the card text, worked by hand, and the reference search.

use super::inert::{LUNATONE, SOLROCK, SWITCH, contents, play_first};
use super::line_rules::answer;
use super::line_rules::{first_options, option_words};
use super::*;
use crate::engine::Session;
use crate::solver::{GoalAnswer, LineStep, OptionPlay, SpeedUps};

const PSYCHIC: &str = "MEE-5";

/// The reference search's odds for the goal from the session's last node.
pub(super) fn reference(s: &Session<'static>, goal: &Goal) -> f64 {
    let record = s.record().clone();
    number(odds(cards(), &record, record.main_line_end(), goal, Horizon::ThisTurn).unwrap())
}

fn rules_odds(s: &Session<'static>, goal: &Goal) -> f64 {
    let GoalAnswer::Odds { odds, .. } = answer(s, goal) else {
        panic!("already true");
    };
    odds
}

/// Ticket 05's Draw 4 board with the Basic Fighting Energy in hand: going second, after a Poké
/// Pad that found nothing (the prizes a Riolu and 5 Psychic Energy), Lunatone Active, Solrock
/// on the Bench, the test-only Draw 4 Supporter, a Basic Fighting Energy and 3 Psychic Energy in
/// hand. The deck: 2 Riolu, `fighting` Basic Fighting Energy (3 in ticket 05's board), the rest
/// Psychic Energy (11 cards).
fn draw_4_with_the_energy_in_hand(fighting: u32) -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (FIGHTING, 1 + fighting),
        (PSYCHIC, 17 - fighting),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        FIGHTING,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn lunar_cycle_before_the_supporters_shuffle_matches_the_reference_search() {
    let s = draw_4_with_the_energy_in_hand(3);
    assert_eq!(s.state().players[0].deck.size(), 11);
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let reference = reference(&s, &goal);
        let odds = rules_odds(&s, &goal);
        eprintln!("{goal:?}: rules {odds}, reference {reference}");
        assert!(
            close(odds, reference),
            "{goal:?}: {odds} vs the reference's {reference}"
        );
    }
}

const LILLIES_DETERMINATION: &str = "MEG-119"; // Supporter: shuffle your hand in, draw 6 (8 with 6 prizes)

/// Going second, after a Poké Pad that found nothing and a Psychic Energy attached (the prizes
/// 6 Psychic Energy): Lunatone Active, Solrock on the Bench; Lillie's Determination, the only
/// Basic Fighting Energy left and 2 Psychic Energy in hand. The deck: 2 Riolu and 33 Psychic
/// Energy (35 cards). `fighting_in_deck` more Basic Fighting Energy in the deck instead of as
/// many Psychic Energy.
fn lillies_and_the_energy_in_hand(fighting_in_deck: u32) -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (LILLIES_DETERMINATION, 1),
        (RIOLU, 2),
        (FIGHTING, 1 + fighting_in_deck),
        (PSYCHIC, 42 - fighting_in_deck),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [PSYCHIC; 6];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(crate::engine::Command::AttachEnergy { card: energy, onto })
        .unwrap();
    s
}

fn c(n: u32, k: u32) -> f64 {
    choose(n, k)
}

#[test]
fn with_the_only_fighting_energy_in_hand_lunar_cycle_before_lillies_wins_by_the_closed_forms() {
    // "Riolu in hand", 2 Riolu in the 35-card deck, Lillie's draws 8 (6 prizes).
    // Before: Lunar Cycle discards the Energy and draws 3 of 35; with no Riolu, Lillie's
    // shuffles the 2 Psychic Energy and the 3 drawn back (37 cards) and draws 8.
    let lunar = 1.0 - c(33, 3) / c(35, 3);
    let before = lunar + (1.0 - lunar) * (1.0 - c(35, 8) / c(37, 8));
    // After: Lillie's shuffles the Energy and 2 Psychic Energy back (38 cards) and draws 8;
    // with no Riolu but the Energy drawn back, Lunar Cycle draws 3 of the 30 left.
    let lillies = 1.0 - c(36, 8) / c(38, 8);
    let energy_no_riolu = c(35, 7) / c(38, 8);
    let after = lillies + energy_no_riolu * (1.0 - c(28, 3) / c(30, 3));
    eprintln!("before {before}, after {after}");
    assert!(before > after);
    let s = lillies_and_the_energy_in_hand(0);
    assert_eq!(s.state().players[0].deck.size(), 35);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    let options: Vec<_> = first_options(&tree.root).iter().map(option_words).collect();
    assert_eq!(options.len(), 2, "{options:?}");
    assert_eq!((options[0].0, options[0].1), (OptionPlay::UseAbility, LUNATONE));
    assert!(close(options[0].2, before), "{options:?} vs {before}");
    assert_eq!((options[1].0, options[1].1), (OptionPlay::KeepAbility, LUNATONE));
    assert!(close(options[1].2, after), "{options:?} vs {after}");
    assert!(close(odds, before));
}

#[test]
fn with_many_fighting_energy_left_in_the_deck_lunar_cycle_after_the_supporter_wins() {
    // 7 of the 11 cards are Basic Fighting Energy: the Supporter's draw almost always gives
    // Lunar Cycle an Energy, and its 3 cards then come from the cards the Supporter didn't
    // draw, not shuffled back. Equal to the reference search, the kept option first.
    let s = draw_4_with_the_energy_in_hand(7);
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let reference = reference(&s, &goal);
        let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
            panic!("already true");
        };
        let options: Vec<_> = first_options(&tree.root).iter().map(option_words).collect();
        eprintln!("{goal:?}: {options:?}, reference {reference}");
        assert_eq!(options[0].0, OptionPlay::KeepAbility, "{options:?}");
        assert!(options[0].2 > options[1].2, "{options:?}");
        assert!(close(odds, reference), "{odds} vs the reference's {reference}");
    }
}

/// Going second, after a Poké Pad that found nothing (the prizes a Riolu and 5 Psychic
/// Energy): Lunatone Active, Solrock on the Bench with the first `bench - 1` cards of `hand`,
/// the Draw 4 Supporter and the rest of `hand` in hand, and `draw` for the turn. The deck: 2
/// Riolu and `rest` (11 cards).
pub(super) fn lunar_cycle_draw_4_and(
    hand: [&str; 3],
    bench: usize,
    draw: &str,
    rest: &[(&str, u32)],
) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = vec![(POKE_PAD, 1), (DRAW_4_SUPPORTER, 1), (RIOLU, 3), (PSYCHIC, 5)];
    let mut dealt = vec![LUNATONE, SOLROCK];
    dealt.extend_from_slice(&hand);
    for print in dealt.iter().chain([&draw]) {
        add(&mut list, print, 1);
    }
    dealt.extend([POKE_PAD, DRAW_4_SUPPORTER]);
    for (print, n) in rest {
        add(&mut list, print, *n);
    }
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(contents(&list), &dealt, bench, &prizes, draw);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 11);
    s
}

/// The Lunar Cycle board with 2 Gravity Mountain and Draw 2 Pokémon in the deck (after the
/// first search, Poké Pad): a group of Lunar Cycle's draw that reached the Stadium's limit of 1
/// holds one, and Draw 2 Pokémon's draw before the shuffle then counts Stadiums with the
/// harmless cards (a harmless Stadium in hand takes the turn's Stadium play, M6a 26).
pub(super) fn lunar_cycle_and_a_stadium() -> Session<'static> {
    use crate::cards::testing::{BLANK_SUPPORTER, DRAW_2_POKEMON};
    const GRAVITY_MOUNTAIN: &str = "SSP-177"; // Stadium, no card file
    lunar_cycle_draw_4_and(
        [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
        1,
        BLANK_SUPPORTER,
        &[
            (FIGHTING, 3),
            (GRAVITY_MOUNTAIN, 2),
            (BLANK_SUPPORTER, 3),
            (DRAW_2_POKEMON, 1),
        ],
    )
}

/// The Lunar Cycle board with an Air Balloon in hand, 3 more and Energy Draw 2 Pokémon in the
/// deck: a group of Lunar Cycle's draw that reached the Tools' limit of 1 (2 Pokémon in play,
/// 1 Air Balloon in hand) holds one or more; Energy Draw 2 Pokémon then goes onto the Bench, so
/// Energy Draw 2's draw before the shuffle has room for one more Tool and counts Air Balloon
/// apart. That is `NotExact`, rightly: a hand of the group with 2 more Air Balloons plays one
/// more before the shuffle than a hand with 1.
pub(super) fn lunar_cycle_and_a_tool() -> Session<'static> {
    use crate::cards::testing::{BLANK_SUPPORTER, ENERGY_DRAW_2_POKEMON};
    lunar_cycle_draw_4_and(
        [FIGHTING, AIR_BALLOON, BLANK_SUPPORTER],
        1,
        BLANK_SUPPORTER,
        &[
            (FIGHTING, 3),
            (AIR_BALLOON, 3),
            (BLANK_SUPPORTER, 2),
            (ENERGY_DRAW_2_POKEMON, 1),
        ],
    )
}

/// Air Balloon: a Tool whose card file only changes Retreat Costs, so it plays to no effect for
/// a goal in the hand.
pub(super) const AIR_BALLOON: &str = "ASC-181";

#[test]
fn a_harmless_stadium_in_hand_leaves_a_later_draw_before_the_shuffle_exact_and_matches_the_reference_search()
{
    // Lunar Cycle may draw a Gravity Mountain, played before the Supporter. Draw 2 Pokémon's
    // draw then counts the second as harmless: the hand's Gravity Mountain already takes the
    // turn's Stadium play (it was NotExact).
    let s = lunar_cycle_and_a_stadium();
    let goal = in_hand(RIOLU, 1);
    let reference = reference(&s, &goal);
    let odds = rules_odds(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}

fn add<'a>(list: &mut Vec<(&'a str, u32)>, print: &'a str, n: u32) {
    match list.iter_mut().find(|(p, _)| *p == print) {
        Some((_, k)) => *k += n,
        None => list.push((print, n)),
    }
}

/// The board's answers for 1 and 2 Riolu equal the reference search's, with Lunar Cycle used
/// before the Supporter in at least one.
pub(super) fn equal_to_the_reference_with_lunar_cycle_first(s: &Session<'static>) {
    let mut used_first = false;
    for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
        let reference = reference(s, &goal);
        let GoalAnswer::Odds { odds, tree, .. } = answer(s, &goal) else {
            panic!("already true");
        };
        let options: Vec<_> = first_options(&tree.root).iter().map(option_words).collect();
        eprintln!("{goal:?}: {options:?}, reference {reference}");
        used_first |= options[0].0 == OptionPlay::UseAbility;
        assert!(
            close(odds, reference),
            "{goal:?}: {odds} vs the reference's {reference}"
        );
    }
    assert!(used_first, "Lunar Cycle is never used before the Supporter");
}

#[test]
fn a_harmless_item_drawn_before_the_shuffle_is_played_and_its_group_matches_the_reference_search() {
    // Lunar Cycle's 3 cards may hold Blank Items, each played before the Supporter (one card
    // fewer shuffled back), or Psychic Energy, of which the hand already holds one to attach.
    let s = lunar_cycle_draw_4_and(
        [FIGHTING, PSYCHIC, PSYCHIC],
        1,
        PSYCHIC,
        &[(FIGHTING, 3), (BLANK_ITEM, 3), (PSYCHIC, 3)],
    );
    equal_to_the_reference_with_lunar_cycle_first(&s);
}

#[test]
fn two_energy_drawn_before_the_shuffle_attach_one_and_the_group_matches_the_reference_search() {
    // No Energy to attach in hand (Blank Supporters, never played): of the Psychic Energy
    // Lunar Cycle draws, one is attached and the rest go back with the shuffle, like the Blank
    // Supporters it draws.
    let s = lunar_cycle_draw_4_and(
        [
            FIGHTING,
            crate::cards::testing::BLANK_SUPPORTER,
            crate::cards::testing::BLANK_SUPPORTER,
        ],
        1,
        BLANK_SUPPORTER,
        &[(PSYCHIC, 6), (BLANK_SUPPORTER, 3)],
    );
    equal_to_the_reference_with_lunar_cycle_first(&s);
}

#[test]
fn more_basics_drawn_than_the_bench_holds_bench_what_fits_and_the_group_matches_the_reference_search() {
    // Solrock and 3 Makuhita on the Bench: room for one more. Of the Makuhita Lunar Cycle
    // draws, one is benched and the rest go back with the shuffle.
    let s = lunar_cycle_draw_4_and(
        [MAKUHITA, MAKUHITA, MAKUHITA],
        4,
        FIGHTING,
        &[(MAKUHITA, 3), (PSYCHIC, 6)],
    );
    equal_to_the_reference_with_lunar_cycle_first(&s);
}

#[test]
fn a_group_that_reaches_the_goal_from_lunar_cycles_draw_plays_no_harmless_card() {
    // The Blank Item board: where Lunar Cycle draws a Riolu, the line ends there, with no
    // Blank Item played and no Energy attached.
    let s = lunar_cycle_draw_4_and(
        [FIGHTING, PSYCHIC, PSYCHIC],
        1,
        PSYCHIC,
        &[(FIGHTING, 3), (BLANK_ITEM, 3), (PSYCHIC, 3)],
    );
    let GoalAnswer::Odds { tree, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    let used = &first_options(&tree.root)[0];
    assert_eq!(used.play, OptionPlay::UseAbility);
    let mut step = &*used.line;
    let outcomes = loop {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => step = next,
            LineStep::Chance { outcomes, .. } => break outcomes,
            other => panic!("no draw: {other:?}"),
        }
    };
    let reached: Vec<_> = outcomes.iter().filter(|o| o.odds == 1.0).collect();
    assert!(!reached.is_empty());
    for outcome in reached {
        assert!(
            matches!(outcome.next.as_deref(), Some(LineStep::End { reached: true })),
            "{:?} plays on: {:?}",
            outcome.group,
            outcome.next
        );
    }
}

#[test]
fn a_switch_drawn_before_the_shuffle_is_played_onto_a_benched_pokemon_and_matches_the_reference_search() {
    // Switch is harmless for an In hand goal: which Benched Pokémon it switches in changes
    // nothing, so the first one is picked (Solrock and Makuhita on the Bench).
    let s = lunar_cycle_draw_4_and(
        [MAKUHITA, FIGHTING, PSYCHIC],
        2,
        PSYCHIC,
        &[(FIGHTING, 3), (SWITCH, 3), (PSYCHIC, 3)],
    );
    equal_to_the_reference_with_lunar_cycle_first(&s);
}

/// The line rules' odds and positions, with the tables of draw values and of the searches'
/// lines (`transpositions`) on or off.
fn odds_and_positions(s: &Session<'static>, goal: &Goal, tables: bool) -> (f64, u64) {
    let record = s.record().clone();
    let mut q = super::line_rules::question(&record, goal);
    q.speed_ups = SpeedUps {
        transpositions: tables,
        ..SpeedUps::ALL
    };
    match crate::solver::rules_attempt(&q, u64::MAX).unwrap() {
        crate::solver::Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            positions,
        } => (odds, positions),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_tables_give_the_same_answers_as_without_them_and_save_positions_with_the_energy_in_hand() {
    let boards = [
        draw_4_with_the_energy_in_hand(3),
        draw_4_with_the_energy_in_hand(7),
        lillies_and_the_energy_in_hand(0),
        lunar_cycle_draw_4_and(
            [FIGHTING, PSYCHIC, PSYCHIC],
            1,
            PSYCHIC,
            &[(FIGHTING, 3), (BLANK_ITEM, 3), (PSYCHIC, 3)],
        ),
        lunar_cycle_draw_4_and(
            [FIGHTING, BLANK_SUPPORTER, BLANK_SUPPORTER],
            1,
            BLANK_SUPPORTER,
            &[(PSYCHIC, 6), (BLANK_SUPPORTER, 3)],
        ),
        lunar_cycle_draw_4_and(
            [MAKUHITA, MAKUHITA, MAKUHITA],
            4,
            FIGHTING,
            &[(MAKUHITA, 3), (PSYCHIC, 6)],
        ),
    ];
    for (i, s) in boards.iter().enumerate() {
        for goal in [in_hand(RIOLU, 1), in_hand(RIOLU, 2)] {
            let (with, saved) = odds_and_positions(s, &goal, true);
            let (without, all) = odds_and_positions(s, &goal, false);
            eprintln!("board {i}, {goal:?}: {with} in {saved} positions, {without} in {all}");
            assert_eq!(with, without, "board {i}, {goal:?}");
            if i == 0 {
                assert!(
                    saved < all,
                    "{goal:?}: {saved} positions with the tables, {all} without"
                );
            }
        }
    }
}

/// The answer at a thinning level (#103).
fn answer_at(s: &Session<'static>, goal: &Goal, thinning: crate::solver::Thinning) -> GoalAnswer {
    let record = s.record().clone();
    let q = crate::solver::Question {
        thinning,
        ..super::line_rules::question(&record, goal)
    };
    match crate::solver::rules_attempt(&q, u64::MAX).unwrap() {
        crate::solver::Attempt::Answer { answer, .. } => answer,
        other => panic!("{other:?}"),
    }
}

/// Lunar Cycle used first: its draw's groups (with the no-way ones), and whether a line after
/// it plays a Blank Item.
fn lunar_cycles_draw(answer: &GoalAnswer) -> (u32, bool) {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let used = first_options(&tree.root)
        .iter()
        .find(|o| o.play == OptionPlay::UseAbility)
        .expect("Lunar Cycle used before the Supporter");
    let mut step = &*used.line;
    let (outcomes, no_way) = loop {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => step = next,
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { outcomes, no_way, .. } => break (outcomes, no_way),
            LineStep::End { .. } => panic!("no draw"),
        }
    };
    let groups = outcomes.iter().map(|o| o.groups.unwrap_or(1)).sum::<u32>() + no_way.map_or(0, |n| n.count);
    // A line after the draw plays a Blank Item the draw brought.
    let plays_blank = outcomes.iter().any(|o| {
        let drawn: Vec<u32> = o
            .nodes
            .iter()
            .flat_map(|n| &n.action.changes)
            .flat_map(|c| match &c.kind {
                crate::game::action::ChangeKind::Draw { cards, .. } => cards
                    .iter()
                    .filter(|nc| nc.card.as_deref() == Some(BLANK_ITEM))
                    .map(|nc| nc.id)
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        let mut step = o.next.as_deref();
        while let Some(st) = step {
            step = match st {
                LineStep::Command { command, next, .. } => {
                    if let crate::engine::Command::PlayCard { card } = command
                        && drawn.contains(card)
                    {
                        return true;
                    }
                    Some(&**next)
                }
                LineStep::Choice { next, .. } => Some(&**next),
                LineStep::Options { options, .. } => Some(&*options[0].line),
                LineStep::Chance { .. } | LineStep::End { .. } => None,
            };
        }
        false
    });
    (groups, plays_blank)
}

#[test]
fn at_no_thinning_lunar_cycles_draw_keeps_no_blank_item_apart_and_plays_none() {
    // The Blank Item board (#103): at "All thinning" Lunar Cycle's draw keeps apart how many
    // Blank Items it drew, each played before the Supporter (a smaller deck to draw from); at
    // "No thinning" no harmless play is made, so the Blank Items are counted with the rest:
    // fewer groups, none plays a Blank Item, and odds no higher. "No thinning searches" has no
    // thinning search to drop here: the same as "All thinning".
    use crate::solver::Thinning;
    let s = lunar_cycle_draw_4_and(
        [FIGHTING, PSYCHIC, PSYCHIC],
        1,
        PSYCHIC,
        &[(FIGHTING, 3), (BLANK_ITEM, 3), (PSYCHIC, 3)],
    );
    let goal = in_hand(RIOLU, 1);
    let all = answer_at(&s, &goal, Thinning::All);
    let searches = answer_at(&s, &goal, Thinning::NoSearches);
    let none = answer_at(&s, &goal, Thinning::None);
    let odds = |a: &GoalAnswer| match a {
        GoalAnswer::Odds { odds, .. } => *odds,
        _ => panic!("already true"),
    };
    let ((all_groups, all_plays), (none_groups, none_plays)) =
        (lunar_cycles_draw(&all), lunar_cycles_draw(&none));
    eprintln!(
        "all {} ({all_groups} groups), no searches {}, none {} ({none_groups} groups)",
        odds(&all),
        odds(&searches),
        odds(&none)
    );
    assert!(close(odds(&searches), odds(&all)));
    assert!(odds(&none) <= odds(&searches) + 1e-12);
    assert!(all_plays, "a Blank Item drawn is played at All thinning");
    assert!(!none_plays, "no Blank Item is played at No thinning");
    assert!(
        none_groups < all_groups,
        "{none_groups} groups, {all_groups} at All thinning"
    );
}
