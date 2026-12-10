//! Unknown prizes (ticket M6a 09, `docs/solver.md`, "Draw groups", "Unknown prizes"): before
//! the player's first deck search, the line rules group a draw and the first search's `Prizes`
//! chance by each tracked card's copies left in the deck, prized or not. Expected odds are
//! closed forms by hand and the reference search (every outcome played out).

use super::inert::{LUNATONE, PSYCHIC, SOLROCK, SWITCH, contents};
use super::line_rules::question;
use super::small_boards::{all_in_hand, board, fighting_gongs_prizes_chance};
use super::*;
use crate::engine::{ChanceKind, Command, Outcome, Pause};
use crate::solver::{Attempt, ChanceStep, GoalAnswer, GroupCards, LineStep, Opened, open, rules_attempt};

fn choose(n: u64, k: u64) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// The line rules' odds for an In hand goal at the end of the session's record.
fn rules_odds(s: &Session, goal: &Goal) -> f64 {
    let record = s.record().clone();
    match rules_attempt(&question(&record, goal), u64::MAX).unwrap() {
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            ..
        } => odds,
        other => panic!("{other:?}"),
    }
}

/// The kinds of chance step the line tree holds, each once, in the order first met.
fn chance_kinds(s: &Session, goal: &Goal) -> Vec<ChanceStep> {
    fn walk(step: &LineStep, out: &mut Vec<ChanceStep>) {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => walk(next, out),
            LineStep::Options { options, .. } => options.iter().for_each(|o| walk(&o.line, out)),
            LineStep::Chance { kind, outcomes, .. } => {
                if !out.contains(kind) {
                    out.push(*kind);
                }
                for branch in outcomes {
                    if let Some(next) = &branch.next {
                        walk(next, out);
                    }
                }
            }
            LineStep::End { .. } => {}
        }
    }
    let record = s.record().clone();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        ..
    } = rules_attempt(&question(&record, goal), u64::MAX).unwrap()
    else {
        panic!("no line tree");
    };
    let mut out = Vec::new();
    walk(&tree.root, &mut out);
    out
}

/// The reference search's odds (every outcome played out) at the end of the session's record.
fn reference_odds(s: &Session, goal: &Goal) -> f64 {
    let record = s.record().clone();
    number(odds(cards(), &record, record.main_line_end(), goal, Horizon::ThisTurn).unwrap())
}

#[test]
fn fighting_gongs_prizes_chance_reaches_riolu_unless_all_3_are_prized() {
    // Fighting Gong is the first look at the deck: which 6 of the 19 unseen cards are prized.
    // It takes a Riolu left in the deck; with all 3 prized nothing can get one.
    let s = fighting_gongs_prizes_chance();
    let closed_form = 1.0 - choose(16, 3) / choose(19, 6);
    let odds = rules_odds(&s, &in_hand(RIOLU, 1));
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn after_the_prizes_chance_each_group_takes_the_card_its_search_was_played_for() {
    // Tiny deck, "Riolu and Mega Lucario ex in hand": only Ultra Ball finds Mega Lucario ex,
    // so it goes first and opens the Prizes chance (6 of the 8 unseen cards: 2 Riolu, 2 Mega
    // Lucario ex, Makuhita, Fighting, Ultra Ball, Poké Pad); Poké Pad then finds Riolu. Both
    // are needed in the 2 cards left in the deck: 2 × 2 of C(8, 2).
    let s = (board("tiny deck after the draw").build)();
    let closed_form = 4.0 / choose(8, 2);
    let odds = rules_odds(&s, &all_in_hand(&["Riolu", "Mega Lucario ex"]));
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

/// Going second, before any deck search: Solrock Active, the test-only Draw 2 Pokémon on the
/// Bench, 5 Psychic Energy in hand, and 3 Riolu, 2 Poké Pad and Psychic Energy among the 12
/// unseen cards (6 of them prizes).
fn draw_2_before_the_first_search() -> Session<'static> {
    let deck = contents(&[
        (SOLROCK, 1),
        (DRAW_2_POKEMON, 1),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (PSYCHIC, 13),
    ]);
    let hand = [
        SOLROCK,
        DRAW_2_POKEMON,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, POKE_PAD, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC)
}

#[test]
fn a_draw_from_the_unknown_deck_is_split_by_the_unseen_cards() {
    // "Riolu in hand": Draw 2 draws 2 of the deck's 6 cards, as likely as 2 of the 12 unseen
    // (the prizes a random 6 of them). A Riolu drawn holds; a Poké Pad drawn opens the Prizes
    // chance and finds a Riolu left in the deck.
    let s = draw_2_before_the_first_search();
    let goal = in_hand(RIOLU, 1);
    let reference = reference_odds(&s, &goal);
    let odds = rules_odds(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
    assert_eq!(chance_kinds(&s, &goal), [ChanceStep::Draw, ChanceStep::Prizes]);
}

/// Going second, before any deck search: Solrock Active; the test-only Draw 4 Supporter (shuffle
/// the hand in, draw 4), Poké Pad and 4 Psychic Energy in hand; 3 Riolu, a Poké Pad and Psychic
/// Energy among the 12 unseen cards (6 of them prizes).
fn draw_4_before_the_first_search() -> Session<'static> {
    let deck = contents(&[
        (SOLROCK, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (PSYCHIC, 13),
    ]);
    let hand = [
        SOLROCK,
        DRAW_4_SUPPORTER,
        POKE_PAD,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, POKE_PAD, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC)
}

#[test]
fn a_draw_after_seen_cards_go_back_in_weighs_the_prizes_by_what_was_seen() {
    // "Riolu in hand": Poké Pad played first (its search opens the Prizes chance) or kept.
    // Kept, it goes back into the deck with the hand, so it isn't a prize: Draw 4's draw comes
    // from a deck where the Poké Pad is likelier than an unseen card (`docs/engine.md`, "Exact
    // after seen cards go back in").
    let s = draw_4_before_the_first_search();
    let goal = in_hand(RIOLU, 1);
    let reference = reference_odds(&s, &goal);
    let odds = rules_odds(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}

#[test]
fn with_only_a_shuffle_and_draw_supporter_its_draw_and_the_prizes_chance_after_are_weighed() {
    // "Riolu in hand", as above with a Psychic Energy for the Poké Pad: the hand (5 Psychic
    // Energy) goes back into the deck, so the deck holds them for sure, and Draw 4's draw and
    // a drawn Poké Pad's Prizes chance both weigh the prizes by what was seen.
    let deck = contents(&[
        (SOLROCK, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (PSYCHIC, 13),
    ]);
    let hand = [
        SOLROCK,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, POKE_PAD, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    let goal = in_hand(RIOLU, 1);
    let reference = reference_odds(&s, &goal);
    let odds = rules_odds(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
    assert_eq!(chance_kinds(&s, &goal), [ChanceStep::Draw, ChanceStep::Prizes]);
}

#[test]
fn a_prizes_chances_groups_are_named_by_the_goal_cards_left_in_the_deck() {
    // Fighting Gong's Prizes chance, "Riolu in hand": whatever else is prized, a Riolu left in
    // the deck is one entry (each part's copies left counted up to what it is short), and every
    // Riolu prized is "No way to the goal".
    let s = fighting_gongs_prizes_chance();
    let goal = in_hand(RIOLU, 1);
    let record = s.record().clone();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        ..
    } = rules_attempt(&question(&record, &goal), u64::MAX).unwrap()
    else {
        panic!("no line tree");
    };
    let LineStep::Command { next, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let LineStep::Chance {
        kind: ChanceStep::Prizes,
        outcomes,
        no_way,
        ..
    } = &**next
    else {
        panic!("{next:?}");
    };
    let all_prized = choose(16, 3) / choose(19, 6);
    assert_eq!(outcomes.len(), 1, "{outcomes:?}");
    let left = &outcomes[0];
    assert_eq!(
        left.group,
        Some(vec![GroupCards {
            count: 1,
            prints: vec![RIOLU.to_string()],
            search: false,
            one_of: false,
            thinnable: false,
        }])
    );
    assert!(close(left.chance, 1.0 - all_prized), "{}", left.chance);
    assert!(close(no_way.unwrap().chance, all_prized));
}

/// Going second, before any deck search, with real cards only (the web's card data has no
/// test-only cards): Fighting Gong, Solrock and 5 Psychic Energy in hand, 3 Riolu among the 22
/// unseen cards (6 of them prizes).
fn gong_before_the_first_search() -> Session<'static> {
    const FIGHTING_GONG: &str = "ASC-187";
    let deck = contents(&[(RIOLU, 3), (FIGHTING_GONG, 2), (SOLROCK, 3), (PSYCHIC, 22)]);
    let hand = [
        SOLROCK,
        FIGHTING_GONG,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, SOLROCK, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC)
}

#[test]
fn the_web_fixture_before_a_first_search_is_answered_by_the_line_rules() {
    // `solver-before-first-search.json`: the web's page test of an early node. "Riolu in hand":
    // Fighting Gong takes a Riolu unless all 3 of the 22 unseen are prized.
    let s = gong_before_the_first_search();
    let closed_form = 1.0 - choose(19, 3) / choose(22, 6);
    let odds = rules_odds(&s, &in_hand(RIOLU, 1));
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    super::line_rules::fixture("solver-before-first-search.json", s.record().to_json());
}

/// Going second, before any deck search: Solrock Active; the test-only Draw 4 Supporter, a
/// blank Item and 5 Psychic Energy in hand; 3 Riolu, 2 Poké Pad, a blank Item, 3 Psychic Energy
/// and 3 Basic Fighting Energy among the 12 unseen cards (6 of them prizes). Draw 4 is played
/// and draws Poké Pad, 2 Psychic Energy and a Basic Fighting Energy: the blank Item and the
/// Psychic Energy went back into the deck before the prizes were known.
fn draw_4_drew_poke_pad() -> Session<'static> {
    let deck = contents(&[
        (SOLROCK, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (BLANK_ITEM, 2),
        (PSYCHIC, 8),
        (FIGHTING, 3),
    ]);
    let hand = [
        SOLROCK,
        DRAW_4_SUPPORTER,
        BLANK_ITEM,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, RIOLU, POKE_PAD, FIGHTING, FIGHTING, BLANK_ITEM];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    let card = crate::cards::testing::in_hand(&s, DRAW_4_SUPPORTER)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    loop {
        match s.pause().clone() {
            Pause::Commands(0) => break,
            Pause::Chance(chance) if matches!(chance.kind, ChanceKind::Cards { .. }) => {
                s.call(Outcome::Cards(prints(&[POKE_PAD, PSYCHIC, PSYCHIC, FIGHTING])))
                    .unwrap();
            }
            Pause::Chance(_) => s.roll().unwrap(),
            other => panic!("{other:?}"),
        }
    }
    s
}

#[test]
fn a_harmless_print_seen_going_back_into_the_deck_is_counted_with_the_harmless_cards_in_the_prizes_chance() {
    // "Riolu in hand" after Draw 4 drew Poké Pad: Poké Pad's search opens the Prizes chance
    // and finds a Riolu unless all 3 are prized. The blank Item and Psychic Energy are harmless
    // here, but went back into the deck before the prizes were known, so their prize weights
    // aren't even (a copy seen going back is never a prize).
    let s = draw_4_drew_poke_pad();
    let goal = in_hand(RIOLU, 1);

    // The closed form, by Bayes over what of the 12 unseen cards is prized (r Riolu, q Poké
    // Pad, b blank Item, p Psychic, f Fighting): the prior C(3, r) C(2, q) C(1, b) C(3, p)
    // C(3, f), times the ways Draw 4 drew Poké Pad, 2 Psychic and a Fighting from the deck the
    // prizes left with the 6 cards of the hand shuffled in.
    let c = |n: i64, k: i64| if n < 0 { 0.0 } else { choose(n as u64, k as u64) };
    let (mut all, mut all_riolu) = (0.0, 0.0);
    for r in 0..=3 {
        for q in 0..=2 {
            for b in 0..=1 {
                for p in 0..=3 {
                    let f = 6 - r - q - b - p;
                    if !(0..=3).contains(&f) {
                        continue;
                    }
                    let prior = c(3, r) * c(2, q) * c(1, b) * c(3, p) * c(3, f);
                    let drew = c(2 - q, 1) * c(3 - p + 5, 2) * c(3 - f, 1);
                    all += prior * drew;
                    if r == 3 {
                        all_riolu += prior * drew;
                    }
                }
            }
        }
    }
    let closed_form = 1.0 - all_riolu / all;
    let odds = rules_odds(&s, &goal);
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");

    // The Prizes chance's groups: by Riolu and Poké Pad prized (pool 3 and 1), the harmless
    // cards together: 4 × 2 = 8. With the blank Item and Psychic Energy each a class (at most
    // the 1 and 3 unseen prized) and Fighting (2 left in the pool) the harmless cards, every
    // split of 6 over (3, 1, 1, 3, 2) would be a group.
    let record = s.record().clone();
    let Opened::Search(search, mut s) = open(
        cards(),
        &record,
        record.main_line_end(),
        &goal,
        Horizon::ThisTurn,
        None,
        SpeedUps::ALL,
        u64::MAX,
    )
    .unwrap() else {
        panic!("already true");
    };
    let card = crate::cards::testing::in_hand(&s, POKE_PAD)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert!(
        matches!(chance.kind, ChanceKind::Prizes { .. }),
        "{:?}",
        chance.kind
    );
    let alternatives = crate::solver::pieces::alternatives(&goal).unwrap();
    let needs = crate::solver::pieces::needs(&alternatives[0]);
    let groups = search
        .draw_groups(&s, &chance, &needs, true, true, Some(&[]), false, true)
        .expect("the Prizes chance is grouped")
        .groups();
    let mut own_classes = 0;
    for r in 0..=3 {
        for q in 0..=1 {
            for b in 0..=1 {
                for p in 0..=3 {
                    own_classes += u32::from((0..=2).contains(&(6 - r - q - b - p)));
                }
            }
        }
    }
    assert_eq!(groups.len(), 8);
    assert_eq!(own_classes, 34);
    let total: f64 = groups.iter().map(|g| g.chance).sum();
    assert!(close(total, 1.0), "{total}");
}

/// Going second, before any deck search, a small board like mlucario-ceruledge node 24 (M6a
/// 24): Lunatone Active with a Psychic Energy attached, Solrock on the Bench; Fighting Gong,
/// Lillie's Determination, the only Basic Fighting Energy and a Psychic Energy in hand. Among
/// the 17 unseen cards (6 of them prizes): 3 Makuhita, 3 Switch and 2 Riolu, which the line can
/// play before Lillie's shuffle, and 9 Psychic Energy, which it can't (the Energy for the turn
/// is attached), `hariyama` of them Hariyama instead (no Makuhita in play: harmless too).
pub(super) fn gong_lunar_cycle_and_lillies(hariyama: u32) -> Session<'static> {
    const FIGHTING_GONG: &str = "ASC-187";
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (FIGHTING_GONG, 1),
        (LILLIES_DETERMINATION, 1),
        (FIGHTING, 1),
        (MAKUHITA, 3),
        (SWITCH, 3),
        (RIOLU, 2),
        (HARIYAMA, hariyama),
        (PSYCHIC, 12 - hariyama),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        FIGHTING_GONG,
        LILLIES_DETERMINATION,
        FIGHTING,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [MAKUHITA, SWITCH, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card: energy, onto }).unwrap();
    s
}

#[test]
fn the_prizes_chance_counts_apart_the_cards_the_line_can_play_before_a_shuffle() {
    // "2 Makuhita in hand": Fighting Gong opens the Prizes chance and takes a Makuhita, Lunar
    // Cycle draws 3, and Riolu and Switch drawn can be played before Lillie's shuffles the hand
    // back. Which of them were prized changes that draw's chances, so the Prizes chance can't
    // count them with the Psychic Energy (it did: NotExact at Lunar Cycle's draw). And when
    // Lunar Cycle comes first, Gong's Prizes chance counts them exactly, so Lunar Cycle's draw
    // may count a class below its limit apart only because each of its groups has that count
    // exactly.
    let s = gong_lunar_cycle_and_lillies(0);
    let goal = in_hand(MAKUHITA, 2);
    let reference = reference_odds(&s, &goal);
    let odds = rules_odds(&s, &goal);
    eprintln!("rules {odds}, reference {reference}");
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}

/// The board with 3 Hariyama after Lunar Cycle drew `drawn` (paying with the Basic Fighting
/// Energy), before the first deck search.
fn after_lunar_cycle_drew(drawn: &[&str]) -> Session<'static> {
    let mut s = gong_lunar_cycle_and_lillies(3);
    let lunatone = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::UseAbility { pokemon: lunatone }).unwrap();
    while let Pause::Choice(choice) = s.pause().clone() {
        s.answer(&choice.options[..choice.min as usize]).unwrap();
    }
    s.call(Outcome::Cards(prints(drawn))).unwrap();
    s
}

#[test]
fn lunar_cycle_hands_that_differ_only_in_a_harmless_card_have_the_same_odds_after_lillies() {
    // q-dialogs node 18's case (M6a 25): Lunar Cycle draws before the first deck search and
    // counts Hariyama and the Psychic Energy together (both harmless for "2 Makuhita in
    // hand"). Lillie's Determination shuffles the hand back, so the one drawn is seen going
    // back into the deck and its prize weights aren't even. The reference search gives every
    // such hand the same odds: the group's value holds for all of them.
    let goal = in_hand(MAKUHITA, 2);
    for alike in [
        [[HARIYAMA, PSYCHIC, PSYCHIC], [HARIYAMA, HARIYAMA, PSYCHIC]],
        [[HARIYAMA, HARIYAMA, HARIYAMA], [HARIYAMA, HARIYAMA, PSYCHIC]],
        [[SWITCH, PSYCHIC, PSYCHIC], [SWITCH, HARIYAMA, PSYCHIC]],
    ] {
        let [a, b] = alike.map(|drawn| reference_odds(&after_lunar_cycle_drew(&drawn), &goal));
        assert!(close(a, b), "{alike:?}: {a} vs {b}");
    }
}

#[test]
fn a_draw_before_the_first_search_then_lillies_draw_matches_the_reference() {
    // The same board before Lunar Cycle: Lillie's Determination's draw tracks Hariyama and the
    // Psychic Energy seen going back into the deck, which Lunar Cycle's draw counted together.
    // Both are harmless, so that is no split (it was NotExact).
    let s = gong_lunar_cycle_and_lillies(3);
    let goal = in_hand(MAKUHITA, 2);
    let reference = reference_odds(&s, &goal);
    let odds = rules_odds(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}

#[test]
fn inside_lillies_draw_which_harmless_print_went_back_changes_the_odds() {
    // Why Lillie's Determination's draw still tracks the prints seen going back (M6a 25): its
    // hands that differ only in a harmless card, Hariyama seen going back or a Psychic Energy,
    // tell the player different things about the prizes, so the reference search gives them
    // different odds (Fighting Gong then finds the second Makuhita unless both are prized).
    let goal = in_hand(MAKUHITA, 2);
    const FIGHTING_GONG: &str = "ASC-187";
    let after_lillies = |harmless: [&'static str; 4]| {
        let mut s = after_lunar_cycle_drew(&[HARIYAMA, PSYCHIC, PSYCHIC]);
        let lillie = crate::cards::testing::in_hand(&s, LILLIES_DETERMINATION)[0];
        s.submit(Command::PlayCard { card: lillie }).unwrap();
        let mut drawn = vec![FIGHTING_GONG, MAKUHITA, SWITCH, RIOLU];
        drawn.extend(harmless);
        s.call(Outcome::Cards(prints(&drawn))).unwrap();
        reference_odds(&s, &goal)
    };
    let psychic = after_lillies([PSYCHIC; 4]);
    let hariyama = after_lillies([HARIYAMA, HARIYAMA, PSYCHIC, PSYCHIC]);
    assert!(!close(psychic, hariyama), "{psychic} vs {hariyama}");
}
