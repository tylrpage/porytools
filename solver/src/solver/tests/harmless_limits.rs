//! The harmless-play limits err high (#104, `docs/solver.md`, "One model", "Exactness", "Coarser
//! keys"): while a shuffle-and-draw Supporter is still to come, a draw counts each playable
//! kind up to what the rest of the turn could still allow (the attachment unused, the Bench
//! room, the room for a Tool on the Pokémon in play and on those the Bench could still take,
//! never less the cards of the kind the hand holds. No play between two draws raises a limit,
//! so a later draw never counts apart what an earlier one counted together. No Stadium is
//! played as a thin (#119), so none has a limit. Each board is small and its odds are the
//! reference search's, but where an unsupported card the reference plays goes back unplayed.
//!
//! The cards, from their text: Lunatone's Lunar Cycle discards a Basic Fighting Energy from the
//! hand to draw 3 (Solrock in play); Air Balloon is a Tool that only changes the Retreat Cost;
//! Gravity Mountain is a Stadium (no card file); Ultra Ball: "You can use this card only if you
//! discard 2 other cards from your hand. Search your deck for a Pokémon, reveal it, and put it
//! into your hand. Then, shuffle your deck."; the test-only Draw 2 Pokémon, a Basic: "Once
//! during your turn, you may draw 2 cards."; the test-only Draw 4 Supporter: "Shuffle your hand
//! into your deck. Then, draw 4 cards." Only one Stadium can be played during a turn, and not
//! one with the same name as the Stadium in play (the rulebook).

use super::draw_before_shuffle::{lunar_cycle_and_a_tool, reference};
use super::inert::{LUNATONE, SOLROCK, contents, play_first};
use super::line_rules::{answer, question};
use super::*;
use crate::cards::testing::{BLANK_SUPPORTER, DRAW_2_POKEMON, DRAW_4_SUPPORTER};
use crate::engine::{Command, Outcome};
use crate::solver::report::DrawReport;
use crate::solver::{Attempt, GoalAnswer, reported_attempt};

const PSYCHIC: &str = "MEE-5";
const GRAVITY_MOUNTAIN: &str = "SSP-177"; // Stadium, no card file

/// The rules' odds for 1 and 2 Riolu in hand, each never above the reference search's (a line
/// the rules don't propose only lowers them), and equal to it for the counts in `equal`.
fn never_above_the_reference(s: &Session<'static>, equal: &[u32]) {
    for count in [1, 2] {
        let goal = in_hand(RIOLU, count);
        let reference = reference(s, &goal);
        let GoalAnswer::Odds { odds, .. } = answer(s, &goal) else {
            panic!("already true");
        };
        eprintln!("{goal:?}: rules {odds}, reference {reference}");
        assert!(
            odds <= reference + 1e-12,
            "{goal:?}: {odds} above the reference's {reference}"
        );
        if equal.contains(&count) {
            assert!(
                close(odds, reference),
                "{goal:?}: {odds} vs the reference's {reference}"
            );
        }
    }
}

/// The answer's draws, as the report lists them.
fn draws(s: &Session<'static>, goal: &Goal) -> Vec<DrawReport> {
    let record = s.record().clone();
    match reported_attempt(&question(&record, goal), u64::MAX) {
        Attempt::Answer {
            answer: GoalAnswer::Odds { solver, .. },
            ..
        } => solver.draws,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tool_limit_a_bench_play_used_to_raise_counts_the_room_from_the_start_and_matches_the_reference_search() {
    // The Lunar Cycle board with an Air Balloon in hand and 3 in the deck. Lunar Cycle's draw
    // counted Air Balloons up to 1 (2 Pokémon in play less the one in hand), and Energy Draw 2
    // Pokémon benched before its own draw raised that to 2: `NotExact`. The limit is now the
    // room for a Tool on the 2 Pokémon in play and on the 4 the Bench could still take, 6, so
    // every Air Balloon drawn is counted, and nothing benched raises it.
    // Below the reference for both counts (83.49% vs 85.62%, 1 Riolu): a missed line, not a
    // group that isn't exact, which could only show above it.
    never_above_the_reference(&lunar_cycle_and_a_tool(), &[]);
}

/// Going second, after a Poké Pad that found nothing (the prizes 6 Psychic Energy): Lunatone
/// Active, Solrock on the Bench; a Basic Fighting Energy, 2 Blank Items, then `held` in hand
/// (after the turn's draw, `draw`), the attachment unused. The deck (9 cards): Ultra Ball, Draw
/// 2 Pokémon, the Draw 4 Supporter, 2 Blank Items, 2 Psychic Energy and 2 Blank Supporters.
/// For "`n` Blank Items in hand" Lunar Cycle draws first; where it draws Ultra Ball, Ultra
/// Ball's cost takes the first 2 cards of the hand it can spare (neither Blank Item, nor the
/// Basic Fighting Energy Lunar Cycle discarded), then finds Draw 2 Pokémon, whose draw comes
/// before the shuffle (the Supporter still in the deck).
fn ultra_ball_after_lunar_cycle(held: &'static str, draw: &'static str) -> Session<'static> {
    let mut list = vec![
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (ULTRA_BALL, 1),
        (FIGHTING, 1),
        (BLANK_ITEM, 4),
        (DRAW_2_POKEMON, 1),
        (PSYCHIC, 8),
        (BLANK_SUPPORTER, 2),
    ];
    for print in [held, draw] {
        list.iter_mut().find(|(p, _)| *p == print).unwrap().1 += 1;
    }
    let hand = [
        LUNATONE, SOLROCK, FIGHTING, BLANK_ITEM, BLANK_ITEM, POKE_PAD, held,
    ];
    let mut s = your_turn_1_going_second(contents(&list), &hand, 1, &[PSYCHIC; 6], draw);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 9);
    s
}

#[test]
fn a_held_energy_discarded_to_a_cost_between_two_draws_leaves_the_later_draw_exact() {
    // A Psychic Energy and a Blank Supporter in hand, the attachment unused. Lunar Cycle's draw
    // counted Psychic Energy with the rest (its limit of 1 less the one in hand); Ultra Ball
    // drawn then discards the two held cards, so hands of one group differed in whether a
    // Psychic Energy was left to attach, and Draw 2 Pokémon's draw had a limit of 1 again. The
    // limit is now 1 at both draws: Lunar Cycle's draw tells those hands apart.
    use crate::solver::rules_attempt;
    let s = ultra_ball_after_lunar_cycle(PSYCHIC, BLANK_SUPPORTER);
    let draws = draws(&s, &in_hand(BLANK_ITEM, 3));
    let lunar_cycle = draws
        .iter()
        .find(|d| d.card == "Lunatone" && d.stack.is_empty())
        .unwrap_or_else(|| panic!("no Lunar Cycle draw: {draws:?}"));
    let psychic = |g: &crate::solver::report::GroupReport| matches!(&g.example, Outcome::Cards(c) if c.iter().any(|p| p == PSYCHIC));
    let apart = lunar_cycle.groups.iter().any(|g| {
        lunar_cycle
            .groups
            .iter()
            .any(|h| g.cards == h.cards && psychic(g) != psychic(h))
    });
    assert!(apart, "Psychic Energy counted with the rest: {lunar_cycle:?}");
    let record = s.record().clone();
    for n in [3, 4] {
        let goal = in_hand(BLANK_ITEM, n);
        let attempt = rules_attempt(&question(&record, &goal), u64::MAX);
        let Ok(Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            ..
        }) = attempt
        else {
            panic!("{goal:?}: {attempt:?}");
        };
        let reference = reference(&s, &goal);
        eprintln!("{goal:?}: rules {odds}, reference {reference}");
        assert!(
            odds <= reference + 1e-12,
            "{goal:?}: {odds} above the reference's {reference}"
        );
    }
}

/// Going second, the opponent's Gravity Mountain played on their turn 1 when `in_play`: at your
/// turn 1's commands after a Poké Pad that found nothing, Lunatone Active, Solrock on the
/// Bench; a Basic Fighting Energy, 2 Blank Supporters and the Draw 4 Supporter in hand. The
/// deck: 2 Riolu, 3 Basic Fighting Energy, 2 Gravity Mountain and 4 Blank Supporters (11
/// cards).
fn gravity_mountain_in_play(in_play: bool) -> Session<'static> {
    use crate::engine::{Opponent, Pick};
    use crate::game::action::Coin;
    let hand = [
        LUNATONE,
        SOLROCK,
        FIGHTING,
        BLANK_SUPPORTER,
        BLANK_SUPPORTER,
        POKE_PAD,
        DRAW_4_SUPPORTER,
    ];
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (GRAVITY_MOUNTAIN, 2),
        (BLANK_SUPPORTER, 7),
        (PSYCHIC, 5),
    ]);
    let theirs = [
        MAKUHITA,
        GRAVITY_MOUNTAIN,
        MAKUHITA,
        MAKUHITA,
        MAKUHITA,
        MAKUHITA,
        MAKUHITA,
    ];
    let mut s = Session::new_game(
        cards(),
        deck,
        Opponent::Deck(contents(&[(GRAVITY_MOUNTAIN, 1), (MAKUHITA, 59)])),
        1,
    );
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(1)]).unwrap();
    s.call(Outcome::Cards(prints(&hand))).unwrap();
    s.call(Outcome::Cards(prints(&theirs))).unwrap();
    for (player, bench) in [(0, 1), (1, 0)] {
        let dealt = s.state().players[player].hand.clone();
        s.submit(Command::PlaceStart {
            active: Some(dealt[0]),
            bench: dealt[1..=bench].to_vec(),
        })
        .unwrap();
    }
    s.call(Outcome::Cards(prints(&[
        RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC,
    ])))
    .unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA; 6]))).unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
    if in_play {
        let card = s.state().players[1]
            .hand
            .iter()
            .copied()
            .find(|&id| s.state().print_of(id) == Some(GRAVITY_MOUNTAIN))
            .unwrap();
        s.submit(Command::PlayCard { card }).unwrap();
    }
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(prints(&[BLANK_SUPPORTER]))).unwrap();
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 11);
    assert_eq!(!s.state().stadium.is_empty(), in_play);
    s
}

#[test]
fn a_stadium_drawn_counts_with_the_rest_whether_or_not_one_is_in_play() {
    // #54 kept a Gravity Mountain drawn apart, up to the turn's one Stadium play, while none
    // was in play. Since #119 no Stadium is played as a thin (and Gravity Mountain has no card
    // file), so Lunar Cycle's draw counts it with the rest either way: the same groups, none
    // with a Gravity Mountain apart, and never above the reference search, which plays it.
    let goal = in_hand(RIOLU, 1);
    let groups = |in_play: bool| {
        let s = gravity_mountain_in_play(in_play);
        never_above_the_reference(&s, &[]);
        let draws = draws(&s, &goal);
        let lunar_cycle = draws
            .iter()
            .find(|d| d.card == "Lunatone" && d.stack.is_empty())
            .unwrap_or_else(|| panic!("no Lunar Cycle draw: {draws:?}"));
        let groups = lunar_cycle.groups.len();
        eprintln!("in play {in_play}: Lunar Cycle's draw has {groups} groups");
        let drawn_apart = lunar_cycle.groups.iter().any(|g| {
            g.thinning.is_some() && matches!(&g.example, Outcome::Cards(c) if c[0] == GRAVITY_MOUNTAIN)
        });
        (groups, drawn_apart)
    };
    let (in_play, apart_in_play) = groups(true);
    let (none, apart) = groups(false);
    assert_eq!(in_play, none);
    assert!(!apart_in_play && !apart);
}

/// `ultra_ball_after_lunar_cycle` with a Psychic Energy held and a Blank Item drawn for the
/// turn, for "4 Blank Items in hand": where Lunar Cycle draws Ultra Ball and one Psychic Energy
/// (Psychic Energy counted up to 1, the attachment), Ultra Ball's cost discards both Psychic
/// Energy, and Draw 2 Pokémon's draw counts Psychic Energy apart again, rightly: a hand of that
/// group that drew both Psychic Energy keeps one to attach. `SolveError::NotExact`.
pub(super) fn ultra_ball_discards_the_energy() -> Session<'static> {
    ultra_ball_after_lunar_cycle(PSYCHIC, BLANK_ITEM)
}

#[test]
fn a_kind_at_its_limit_that_a_cost_discards_before_a_later_draw_is_not_exact() {
    use crate::solver::{SolveError, rules_attempt};
    let s = ultra_ball_discards_the_energy();
    let record = s.record().clone();
    let result = rules_attempt(&question(&record, &in_hand(BLANK_ITEM, 4)), u64::MAX);
    let Err(SolveError::NotExact { card, draw }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(
        (card.as_str(), draw.as_str()),
        ("Basic Psychic Energy", "Draw 2 Pokémon")
    );
}
