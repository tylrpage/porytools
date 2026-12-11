//! The line rules with no draw (ticket M6a 03, `docs/solver.md`, "Line rules and draw
//! groups"): rule 1 (the goal already holds), rule 2 (search for what's missing) and rule 6
//! (costs by count), with the prizes known. Expected odds are from the card text (with the
//! deck known and no draw, a search finds its card for sure) and the reference search.

use super::inert::{MEOWTH_EX, SOLROCK, contents, play_first};
use super::small_boards::all_in_hand;
use super::*;
use crate::engine::Pick;
use crate::engine::{Command, Outcome, Session};
use crate::solver::rules::{Step, options_line, play_step};
use crate::solver::{
    Attempt, Expand, GoalAnswer, GroupCards, LineOption, LineStep, OptionPlay, Question, Skip, SolveError,
    rules_attempt,
};

const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon
const LILLIES_DETERMINATION: &str = "MEG-119";
const PSYCHIC: &str = "MEE-5";
const GRAVITY_MOUNTAIN: &str = "SSP-177"; // Stadium, no card file

pub(super) fn question<'a>(record: &'a Record, goal: &'a Goal) -> Question<'a> {
    Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: crate::solver::Thinning::All,
    }
}

/// The line rules' answer for an In hand goal at the end of the session's record.
pub(super) fn answer(s: &Session, goal: &Goal) -> GoalAnswer {
    let record = s.record().clone();
    match rules_attempt(&question(&record, goal), u64::MAX).unwrap() {
        Attempt::Answer { answer, .. } => answer,
        other => panic!("{other:?}"),
    }
}

/// The answer's line played out: its odds, the prints of the cards it plays in order, and the
/// session where it ends.
fn walk(s: &Session<'static>, goal: &Goal) -> (f64, Vec<String>, Session<'static>) {
    let GoalAnswer::Odds { odds, tree, .. } = answer(s, goal) else {
        panic!("already true");
    };
    let mut plays = Vec::new();
    let mut step = &tree.root;
    let mut at = s.clone();
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                if let Command::PlayCard { card } | Command::PlayBasic { card } = command {
                    plays.push(at.state().print_of(*card).unwrap().to_string());
                }
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                at.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { .. } => panic!("no chance step without a draw"),
            LineStep::End { .. } => break,
        }
    }
    (odds, plays, at)
}

fn odds_and_plays(s: &Session<'static>, goal: &Goal) -> (f64, Vec<String>) {
    let (odds, plays, _) = walk(s, goal);
    (odds, plays)
}

/// The prints in the hand where the answer's line ends, sorted.
fn hand_after(s: &Session<'static>, goal: &Goal) -> Vec<String> {
    let (_, _, at) = walk(s, goal);
    let state = at.state();
    let mut hand: Vec<String> = state.players[0]
        .hand
        .iter()
        .map(|&id| state.print_of(id).unwrap().to_string())
        .collect();
    hand.sort();
    hand
}

/// Going second, after a Poké Pad that found nothing (the prizes known): Makuhita Active,
/// `hand` (5 cards), and Riolu, Makuhita, Solrock, searches and Energy in the deck.
fn after_a_first_search(hand: [&str; 5]) -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 3),
        (MAKUHITA, 3),
        (SOLROCK, 2),
        (MEOWTH_EX, 1),
        (LILLIES_DETERMINATION, 1),
        (POKE_PAD, 2),
        (FIGHTING_GONG, 2),
        (ULTRA_BALL, 2),
        (UNCLASSIFIED_ITEM, 1),
        (PSYCHIC, 19),
        (FIGHTING, 10),
    ]);
    let mut full = vec![MAKUHITA, POKE_PAD];
    full.extend(hand);
    let prizes = [RIOLU, MAKUHITA, PSYCHIC, PSYCHIC, PSYCHIC, FIGHTING];
    let mut s = your_turn_1_going_second(deck, &full, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn a_missing_card_is_searched_with_no_cost_before_a_cost() {
    // "Riolu in hand": Fighting Gong finds a Basic Fighting Pokémon with no cost, Ultra Ball
    // only after discarding 2 (owner, 2026-12-03). Riolu is in the deck: 100%.
    let s = after_a_first_search([ULTRA_BALL, FIGHTING_GONG, PSYCHIC, PSYCHIC, PSYCHIC]);
    let (odds, plays) = odds_and_plays(&s, &in_hand(RIOLU, 1));
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [FIGHTING_GONG]);
}

#[test]
fn ultra_balls_discards_never_take_a_search_the_line_still_needs() {
    // "Meowth ex and Riolu in hand": only Ultra Ball finds Meowth ex (a Pokémon with a Rule
    // Box, not Basic Fighting), so it goes first; its 2 discards take Energy, never Fighting
    // Gong, which then finds Riolu. 100%.
    let s = after_a_first_search([ULTRA_BALL, FIGHTING_GONG, PSYCHIC, PSYCHIC, FIGHTING]);
    let goal = all_in_hand(&["Meowth ex", "Riolu"]);
    let (odds, plays) = odds_and_plays(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [ULTRA_BALL, FIGHTING_GONG]);
}

#[test]
fn with_no_search_for_the_goal_card_a_search_finds_a_searching_out() {
    // "Lillie's Determination in hand": no card in the hand finds a Supporter, but Ultra Ball
    // finds Meowth ex, whose Last-Ditch Catch, benched from the hand, finds one. 100%.
    let s = after_a_first_search([ULTRA_BALL, PSYCHIC, PSYCHIC, FIGHTING, FIGHTING]);
    let (odds, plays) = odds_and_plays(&s, &in_hand(LILLIES_DETERMINATION, 1));
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [ULTRA_BALL, MEOWTH_EX]);
}

#[test]
fn a_card_no_line_rule_classifies_is_listed_under_not_considered_and_never_played() {
    // "Riolu in hand" with the test kit's Unclassified Item in the hand: Fighting Gong finds
    // Riolu; the Unclassified Item is never played, and the answer lists it.
    let s = after_a_first_search([UNCLASSIFIED_ITEM, FIGHTING_GONG, PSYCHIC, PSYCHIC, PSYCHIC]);
    let goal = in_hand(RIOLU, 1);
    let (odds, plays) = odds_and_plays(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [FIGHTING_GONG]);
    let GoalAnswer::Odds { not_considered, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert_eq!(not_considered, [UNCLASSIFIED_ITEM]);
}

#[test]
fn a_step_the_engine_refuses_is_an_error_naming_the_card_and_the_step() {
    // Ultra Ball played, then its discard answered with no cards: the engine refuses it.
    let mut s = after_a_first_search([ULTRA_BALL, PSYCHIC, PSYCHIC, FIGHTING, FIGHTING]);
    let ball = crate::cards::testing::in_hand(&s, ULTRA_BALL)[0];
    s.submit(Command::PlayCard { card: ball }).unwrap();
    let Err(err) = play_step(&mut s, &Step::Choice(Vec::new()), "Ultra Ball") else {
        panic!("an empty discard was accepted");
    };
    let SolveError::Refused { card, step, .. } = &err else {
        panic!("{err:?}");
    };
    assert_eq!(card, "Ultra Ball");
    assert_eq!(step, "its discard");
    assert!(err.to_string().contains("Ultra Ball"), "{err}");
}

/// After a first search, Ultra Ball to play (`Command`), then its discard to answer. The hand
/// holds three Psychic (the turn's draw too) and two Fighting.
pub(super) fn ultra_ball_to_play() -> (Session<'static>, Command, Vec<crate::game::Id>) {
    let s = after_a_first_search([ULTRA_BALL, PSYCHIC, PSYCHIC, FIGHTING, FIGHTING]);
    let ball = crate::cards::testing::in_hand(&s, ULTRA_BALL)[0];
    let psychic = crate::cards::testing::in_hand(&s, PSYCHIC);
    (s, Command::PlayCard { card: ball }, psychic)
}

#[test]
fn a_refused_option_is_skipped_and_the_other_option_answers() {
    // "Meowth ex in hand", Ultra Ball's discard with two options: no card (too few: Ultra Ball
    // discards 2, the engine refuses it) and two Psychic. The first is skipped; the second
    // searches Meowth ex from the known deck: 100% (M6a 18, ADR 0007).
    let (s, ball, psychic) = ultra_ball_to_play();
    let record = s.record().clone();
    let goal = in_hand(MEOWTH_EX, 1);
    let options = vec![
        Step::Choice(Vec::new()),
        Step::Choice(psychic[..2].iter().map(|&id| Pick::Card(id)).collect()),
    ];
    let (line, skips) = options_line(&question(&record, &goal), ball, "Ultra Ball", options);
    assert_eq!(line.unwrap().odds(), 1.0);
    let [Skip { card, step, .. }] = skips.as_slice() else {
        panic!("{skips:?}");
    };
    assert_eq!((card.as_str(), step.as_str()), ("Ultra Ball", "its discard"));
}

#[test]
fn when_every_option_is_refused_the_decision_is_still_an_error() {
    // The same discard with only refused options (no card, one card): no line, so the
    // refusal, never 0%.
    let (s, ball, psychic) = ultra_ball_to_play();
    let record = s.record().clone();
    let goal = in_hand(MEOWTH_EX, 1);
    let options = vec![
        Step::Choice(Vec::new()),
        Step::Choice(vec![Pick::Card(psychic[0])]),
    ];
    let (line, _) = options_line(&question(&record, &goal), ball, "Ultra Ball", options);
    let Err(SolveError::Refused { card, step, .. }) = line else {
        panic!("{line:?}");
    };
    assert_eq!((card.as_str(), step.as_str()), ("Ultra Ball", "its discard"));
}

/// Going second, after a Poké Pad that found nothing (the prizes known): Riolu Active, `hand`
/// (5 cards) and a deck with no card that draws, so the reference's best line has no draw.
fn no_draw_board(hand: [&str; 5]) -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 3),
        (MAKUHITA, 2),
        (SOLROCK, 2),
        (HARIYAMA, 2),
        (MEGA_LUCARIO_EX, 2),
        (POKE_PAD, 2),
        (FIGHTING_GONG, 2),
        (ULTRA_BALL, 2),
        (PSYCHIC, 33),
        (FIGHTING, 10),
    ]);
    let mut full = vec![RIOLU, POKE_PAD];
    full.extend(hand);
    let prizes = [MAKUHITA, SOLROCK, HARIYAMA, PSYCHIC, PSYCHIC, FIGHTING];
    let mut s = your_turn_1_going_second(deck, &full, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn with_no_draw_the_line_rules_match_the_reference_search() {
    let boards: [([&str; 5], &[&str]); 8] = [
        (
            [FIGHTING_GONG, ULTRA_BALL, PSYCHIC, PSYCHIC, PSYCHIC],
            &["Makuhita"],
        ),
        (
            [FIGHTING_GONG, ULTRA_BALL, PSYCHIC, PSYCHIC, PSYCHIC],
            &["Makuhita", "Solrock"],
        ),
        (
            [FIGHTING_GONG, ULTRA_BALL, PSYCHIC, PSYCHIC, PSYCHIC],
            &["Makuhita", "Mega Lucario ex"],
        ),
        (
            [POKE_PAD, FIGHTING_GONG, PSYCHIC, PSYCHIC, FIGHTING],
            &["Hariyama", "Makuhita"],
        ),
        (
            [POKE_PAD, FIGHTING_GONG, PSYCHIC, PSYCHIC, FIGHTING],
            &["Hariyama", "Mega Lucario ex"],
        ),
        (
            [ULTRA_BALL, ULTRA_BALL, PSYCHIC, PSYCHIC, FIGHTING],
            &["Mega Lucario ex", "Hariyama"],
        ),
        (
            [FIGHTING_GONG, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC],
            &["Makuhita", "Solrock"],
        ),
        (
            [ULTRA_BALL, MAKUHITA, PSYCHIC, PSYCHIC, PSYCHIC],
            &["Makuhita", "Mega Lucario ex"],
        ),
    ];
    for (hand, names) in boards {
        let s = no_draw_board(hand);
        let goal = all_in_hand(names);
        let record = s.record().clone();
        let reference =
            number(odds(cards(), &record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap());
        let (rules, _) = odds_and_plays(&s, &goal);
        assert!(
            close(rules, reference),
            "{names:?} from {hand:?}: {rules} vs the reference's {reference}"
        );
    }
}

#[test]
fn on_the_kept_small_boards_the_line_rules_are_never_above_and_each_one_below_is_a_listed_missed_line() {
    // Soundness: a line's odds are never above best play (`docs/solver.md`, "Missed lines").
    // Below is a missed line, listed in `missed-lines.json` for the owner's review.
    use crate::solver::missed_lines::{self, MissedLine, Source};
    use crate::solver::positions::{self, Positions};
    let mut found = Vec::new();
    let mut visited = Vec::new();
    for kept in super::small_boards::kept_list() {
        let b = super::small_boards::board(&kept.board);
        let s = (b.build)();
        let names: Vec<&str> = kept.goal.iter().map(String::as_str).collect();
        let goal = all_in_hand(&names);
        let record = s.record().clone();
        let (odds, positions) = match rules_attempt(&question(&record, &goal), u64::MAX).unwrap() {
            Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                positions,
            } => (odds, positions),
            other => panic!("{} {names:?}: {other:?}", kept.board),
        };
        visited.push(Positions::answered(
            Source::SmallBoard {
                board: kept.board.clone(),
            },
            kept.goal.clone(),
            positions,
            odds,
        ));
        assert!(
            odds <= kept.odds + 1e-9,
            "{} {names:?}: {odds} above the kept {}",
            kept.board,
            kept.odds
        );
        if odds < kept.odds - 1e-9 {
            found.push(MissedLine {
                source: Source::SmallBoard {
                    board: kept.board.clone(),
                },
                goal: kept.goal.clone(),
                or: false,
                solver_odds: odds,
                reference_odds: Some(kept.odds),
                better_line: None,
                state: Default::default(),
                note: None,
            });
        }
    }
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), missed_lines::PATH);
    let owns = |m: &MissedLine| matches!(m.source, Source::SmallBoard { .. }) && !m.or;
    missed_lines::check_file(&path, owns, &found);
    // The same runs against the positions baseline (`positions.rs`).
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), positions::PATH);
    positions::check_file(&path, |p| matches!(p.source, Source::SmallBoard { .. }), &visited);
}

#[test]
fn past_the_position_cap_it_is_too_big() {
    // The line plays Fighting Gong, takes Riolu, and checks the goal: more than 2 positions.
    let s = after_a_first_search([ULTRA_BALL, FIGHTING_GONG, PSYCHIC, PSYCHIC, PSYCHIC]);
    let record = s.record().clone();
    let goal = in_hand(RIOLU, 1);
    assert!(matches!(
        rules_attempt(&question(&record, &goal), 2).unwrap(),
        Attempt::TooBig { .. }
    ));
}

/// A committed fixture for the web's tests: checked against `json`, or written when
/// `PORYTOOLS_REWRITE` is set.
pub(super) fn fixture(name: &str, json: String) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PORYTOOLS_REWRITE").is_some() {
        std::fs::write(&path, json + "\n").unwrap();
        return;
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(
        kept.trim_end(),
        json,
        "{name} is out of date: rerun with PORYTOOLS_REWRITE=1"
    );
}

#[test]
fn the_web_fixture_after_a_first_search_is_answered_by_the_line_rules() {
    // `solver-after-first-search.json`: the web's runner and page tests. "Makuhita in hand":
    // Fighting Gong finds it, 100%.
    let s = no_draw_board([FIGHTING_GONG, ULTRA_BALL, PSYCHIC, PSYCHIC, PSYCHIC]);
    let (odds, plays) = odds_and_plays(&s, &in_hand(MAKUHITA, 1));
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [FIGHTING_GONG]);
    fixture("solver-after-first-search.json", s.record().to_json());
}

#[test]
fn the_web_fixtures_of_a_line_tree_with_options_and_groups_are_current() {
    // `solver-options-board.json` and `solver-options-answer.json`: the web's line tree tests.
    // "Makuhita in hand" with Lillie's Determination and Judge in the hand: two options, each
    // with its own draw's groups (a Makuhita drawn, or a Poké Pad to find one).
    const JUDGE: &str = "POR-76";
    let deck = contents(&[
        (RIOLU, 2),
        (MAKUHITA, 3),
        (FIGHTING, 10),
        (LILLIES_DETERMINATION, 2),
        (JUDGE, 2),
        (POKE_PAD, 3),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        JUDGE,
        LILLIES_DETERMINATION,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let prizes = [MAKUHITA, FIGHTING, FIGHTING, FIGHTING, POKE_PAD, RIOLU];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    let answer = answer(&s, &in_hand(MAKUHITA, 1));
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    let options = first_options(&tree.root);
    assert_eq!(options.len(), 2, "{options:?}");
    for option in options {
        let LineStep::Command { next, .. } = &*option.line else {
            panic!("{option:?}");
        };
        let LineStep::Chance { outcomes, .. } = &**next else {
            panic!("{next:?}");
        };
        assert_eq!(outcomes.len(), 2, "{outcomes:?}");
    }
    fixture("solver-options-board.json", s.record().to_json());
    fixture(
        "solver-options-answer.json",
        serde_json::to_string(&answer).unwrap(),
    );
}

#[test]
fn ultra_balls_discards_take_cards_the_line_no_longer_needs() {
    // "Meowth ex and Riolu in hand", with Riolu already held twice and two Fighting Gongs
    // (searches for Riolu, which the line no longer needs). Only Ultra Ball finds Meowth ex:
    // its 2 discards may take the second Riolu, a Fighting Gong or the Psychic Energy drawn
    // for the turn, never the Riolu the goal needs. 100%.
    let s = after_a_first_search([ULTRA_BALL, RIOLU, FIGHTING_GONG, FIGHTING_GONG, RIOLU]);
    let goal = all_in_hand(&["Meowth ex", "Riolu"]);
    let (odds, plays) = odds_and_plays(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [ULTRA_BALL]);
    let hand = hand_after(&s, &goal);
    assert!(
        hand.contains(&RIOLU.to_string()) && hand.contains(&MEOWTH_EX.to_string()),
        "{hand:?}"
    );
}

#[test]
fn one_search_takes_every_copy_the_goal_still_needs() {
    // "2 Riolu in hand" with the test kit's Search 2 Item (up to 2 Pokémon into the hand), the
    // only search: it takes both Riolu. 100%.
    let deck = contents(&[
        (RIOLU, 3),
        (MAKUHITA, 3),
        (POKE_PAD, 1),
        (SEARCH_2_ITEM, 1),
        (PSYCHIC, 52),
    ]);
    let hand = [
        MAKUHITA,
        POKE_PAD,
        SEARCH_2_ITEM,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let (odds, plays) = odds_and_plays(&s, &in_hand(RIOLU, 2));
    assert_eq!(odds, 1.0);
    assert_eq!(plays, [SEARCH_2_ITEM]);
}

/// Going second, after a Poké Pad that found nothing (the prizes known: a Riolu and 5 Psychic
/// Energy): Lillie's Determination and 5 Psychic Energy in hand. The deck holds 2 Riolu, a
/// Poké Pad, a Fighting Gong (each finds Riolu) and 42 Psychic Energy.
fn lillies_and_energy() -> Session<'static> {
    let deck = contents(&[
        (MAKUHITA, 1),
        (POKE_PAD, 2),
        (FIGHTING_GONG, 1),
        (LILLIES_DETERMINATION, 1),
        (RIOLU, 3),
        (PSYCHIC, 52),
    ]);
    let hand = [
        MAKUHITA,
        POKE_PAD,
        LILLIES_DETERMINATION,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

/// `lillies_and_energy` with the turn's Energy attached, so nothing is left to play before
/// Lillie's Determination.
pub(super) fn lillies_the_only_way() -> Session<'static> {
    let mut s = lillies_and_energy();
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card: energy, onto }).unwrap();
    s
}

/// The chances of a chance step's outcomes, summed with its no-way outcomes.
pub(super) fn chances(step: &LineStep) -> f64 {
    let LineStep::Chance { outcomes, no_way, .. } = step else {
        panic!("not a chance step: {step:?}");
    };
    outcomes.iter().map(|o| o.chance).sum::<f64>() + no_way.map_or(0.0, |o| o.chance)
}

#[test]
fn a_shuffle_and_draw_supporter_is_played_and_its_draw_valued_by_its_groups() {
    // "Riolu in hand". Lillie's Determination shuffles the 4 Energy in and draws 8 (6 prizes
    // left) of 50: 2 Riolu, 2 searches that find Riolu (Poké Pad, Fighting Gong), 46 others.
    // Any Riolu or search drawn gets a Riolu (one is left in the deck when a search is drawn
    // and no Riolu): 1 − C(46,8)/C(50,8) = 1 − (42·41·40·39)/(50·49·48·47).
    let closed_form = 1.0 - (42.0 * 41.0 * 40.0 * 39.0) / (50.0 * 49.0 * 48.0 * 47.0);
    let s = lillies_the_only_way();
    let goal = in_hand(RIOLU, 1);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    let LineStep::Command { command, next, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let Command::PlayCard { card } = command else {
        panic!("{command:?}");
    };
    assert_eq!(s.state().print_of(*card), Some(LILLIES_DETERMINATION));
    assert!(
        close(chances(next), 1.0),
        "the groups' chances sum to {}",
        chances(next)
    );
    // The groups: a Riolu drawn, a search drawn and no Riolu (one per search: groups that
    // aren't covered by the count check count each print), nothing that helps.
    let LineStep::Chance { outcomes, .. } = &**next else {
        unreachable!()
    };
    assert!(outcomes.len() <= 6, "{} groups", outcomes.len());
}

#[test]
fn every_harmless_play_comes_before_the_shuffle() {
    // "Riolu in hand", the turn's Energy still in hand: attached first, it leaves the deck
    // Lillie's Determination shuffles into, so the draw is the same as with it attached
    // (1 − C(46,8)/C(50,8)), above playing Lillie's right away (1 − C(47,8)/C(51,8)).
    let closed_form = 1.0 - (42.0 * 41.0 * 40.0 * 39.0) / (50.0 * 49.0 * 48.0 * 47.0);
    let s = lillies_and_energy();
    let goal = in_hand(RIOLU, 1);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    assert!(
        matches!(
            tree.root,
            LineStep::Command {
                command: Command::AttachEnergy { .. },
                ..
            }
        ),
        "{:?}",
        tree.root
    );
}

/// "Riolu in hand" before Lillie's Determination: Makuhita Active, Poké Pad played (taking
/// nothing), the turn's Energy attached, and `four` in the hand with Lillie's. The deck: 2
/// Riolu (one prized), Poké Pad and Fighting Gong (searches that find one), Psychic Energy.
fn lillies_with_four(four: [&str; 4]) -> Session<'static> {
    let mut list = vec![
        (MAKUHITA, 1),
        (POKE_PAD, 2),
        (FIGHTING_GONG, 1),
        (LILLIES_DETERMINATION, 1),
        (RIOLU, 3),
        (PSYCHIC, 48),
    ];
    for print in four {
        match list.iter_mut().find(|(p, _)| *p == print) {
            Some((_, n)) => *n += 1,
            None => list.push((print, 1)),
        }
    }
    let mut hand = vec![MAKUHITA, POKE_PAD, LILLIES_DETERMINATION];
    hand.extend(four);
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(contents(&list), &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card: energy, onto }).unwrap();
    s
}

/// The answer's plays before Lillie's Determination, its odds, and the closed form of a draw
/// of 8 with 4 outs (2 Riolu, 2 searches) from the deck and the hand's cards not played.
fn plays_before_lillies(s: &Session<'static>) -> (Vec<String>, f64, f64) {
    let GoalAnswer::Odds { odds, tree, .. } = answer(s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    let mut before = Vec::new();
    let mut step = &tree.root;
    let mut at = s.clone();
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                if let Command::PlayCard { card } | Command::PlayBasic { card } = command {
                    let print = at.state().print_of(*card).unwrap().to_string();
                    if print == LILLIES_DETERMINATION {
                        break;
                    }
                    before.push(print);
                }
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                at.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            other => panic!("Lillie's Determination isn't played: {other:?}"),
        }
    }
    let me = &s.state().players[0];
    let n = (me.deck.size() as usize + me.hand.len() - 1 - before.len()) as f64;
    let none = (0..4)
        .map(|i| (n - 8.0 - i as f64) / (n - i as f64))
        .product::<f64>();
    (before, odds, 1.0 - none)
}

#[test]
fn a_card_with_no_card_file_is_never_played_as_a_thin() {
    // #119 (owner, 2026-12-10: "better that it doesn't thin when we don't know what it
    // does"): a Blank Item, Heavy Baton (Tool), Gravity Mountain (Stadium) and Roselia (a
    // Basic whose Ability, Poison Point, is unsupported), none with a card file, all go back
    // into the deck with Lillie's shuffle: the draw of 8 is from 50 cards, 1 − C(46,8)/C(50,8).
    const HEAVY_BATON: &str = "TEF-151";
    const ROSELIA: &str = "TEF-8";
    let four = [BLANK_ITEM, HEAVY_BATON, GRAVITY_MOUNTAIN, ROSELIA];
    for print in four {
        let card = cards().of_print(print).unwrap();
        assert!(crate::cards::of(&card.id).is_none(), "{print} has a card file");
    }
    let s = lillies_with_four(four);
    let (before, odds, closed_form) = plays_before_lillies(&s);
    assert!(before.is_empty(), "{before:?}");
    let fifty = 1.0 - (42.0 * 41.0 * 40.0 * 39.0) / (50.0 * 49.0 * 48.0 * 47.0);
    assert!(close(closed_form, fifty), "{closed_form} vs {fifty}");
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn a_basic_unsupported_only_for_its_attacks_is_benched_as_a_thin() {
    // #118 (owner, 2026-12-10): benching a Basic does nothing an attack could change this
    // turn, so Iron Thorns (no card file, an attack with text) is benched before Lillie's; the
    // other three go back: the draw of 8 is from 49 cards, 1 − C(45,8)/C(49,8).
    const HEAVY_BATON: &str = "TEF-151";
    const IRON_THORNS: &str = "TEF-62";
    let card = cards().of_print(IRON_THORNS).unwrap();
    assert!(crate::cards::of(&card.id).is_none());
    assert!(card.abilities.is_empty());
    let s = lillies_with_four([BLANK_ITEM, HEAVY_BATON, GRAVITY_MOUNTAIN, IRON_THORNS]);
    let (before, odds, closed_form) = plays_before_lillies(&s);
    assert_eq!(before, vec![IRON_THORNS]);
    let forty_nine = 1.0 - (41.0 * 40.0 * 39.0 * 38.0) / (49.0 * 48.0 * 47.0 * 46.0);
    assert!(close(closed_form, forty_nine), "{closed_form} vs {forty_nine}");
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn harmless_cards_with_card_files_are_played_as_thins_and_a_stadium_is_not() {
    // Damage Item (only damage), Air Balloon (a Tool changing only Retreat Costs) and a second
    // Makuhita (a Basic with no Ability) are played before Lillie's; Nighttime Mine (a Stadium whose
    // card file changes only costs) waits for its effect to be classified, as before #119,
    // and goes back with the shuffle: the draw is from 47, 1 − C(43,8)/C(47,8).
    use crate::cards::testing::DAMAGE_ITEM;
    const AIR_BALLOON: &str = "ASC-181";
    const NIGHTTIME_MINE: &str = "ASC-197";
    let s = lillies_with_four([DAMAGE_ITEM, AIR_BALLOON, NIGHTTIME_MINE, MAKUHITA]);
    let (mut before, odds, closed_form) = plays_before_lillies(&s);
    before.sort();
    let mut expected = vec![DAMAGE_ITEM, AIR_BALLOON, MAKUHITA];
    expected.sort();
    assert_eq!(before, expected);
    let forty_seven = 1.0 - (39.0 * 38.0 * 37.0 * 36.0) / (47.0 * 46.0 * 45.0 * 44.0);
    assert!(close(closed_form, forty_seven), "{closed_form} vs {forty_seven}");
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

/// Going second, after a Poké Pad that found nothing (the prizes 6 Psychic Energy) and the
/// turn's Energy attached: `supporter`, an Ultra Ball and 3 Psychic Energy in hand, and in the
/// deck 2 Riolu, 2 Basic Fighting Energy, `megas` Mega Lucario ex (no Riolu in play to evolve)
/// and `psychic` Psychic Energy.
fn ultra_ball_before_the_shuffle(supporter: &str, megas: u32, psychic: u32) -> Session<'static> {
    let deck = contents(&[
        (MAKUHITA, 1),
        (POKE_PAD, 1),
        (supporter, 1),
        (ULTRA_BALL, 1),
        (RIOLU, 2),
        (FIGHTING, 2),
        (MEGA_LUCARIO_EX, megas),
        (PSYCHIC, psychic + 10),
    ]);
    let hand = [
        MAKUHITA, POKE_PAD, supporter, ULTRA_BALL, PSYCHIC, PSYCHIC, PSYCHIC,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card: energy, onto }).unwrap();
    s
}

/// "Riolu and a Basic Fighting Energy in hand": Ultra Ball finds Riolu now, but no search
/// finds the Energy, so the draw is needed and shuffles back whatever Ultra Ball found.
fn riolu_and_fighting() -> Goal {
    Goal::And {
        parts: vec![in_hand(RIOLU, 1), in_hand(FIGHTING, 1)],
    }
}

/// Whether the answer's line plays Ultra Ball before its draw.
fn plays_ultra_ball(s: &Session<'static>, tree: &LineStep) -> bool {
    let mut step = tree;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                if let Command::PlayCard { card } = command
                    && s.state().print_of(*card) == Some(ULTRA_BALL)
                {
                    return true;
                }
                step = next;
            }
            LineStep::Choice { next, .. } => step = next,
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { .. } | LineStep::End { .. } => return false,
        }
    }
}

#[test]
fn ultra_ball_kept_beats_ultra_ball_played_in_a_big_deck() {
    // Lillie's Determination draws 8. Kept, Ultra Ball goes back as one more out for Riolu:
    // 50 cards (2 Riolu, 2 Fighting, Ultra Ball, 45 others). Played, it and its 2 discards
    // leave the deck, and what it found goes back: 47 cards (2 Riolu, 2 Fighting, 43 others).
    // By hand over the hands (a Fighting drawn, and a Riolu drawn or Ultra Ball with a Riolu
    // left): kept 21,362/189,175 ≈ 11.3%, played 5,362/59,455 ≈ 9.0%.
    let s = ultra_ball_before_the_shuffle(LILLIES_DETERMINATION, 4, 38);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &riolu_and_fighting()) else {
        panic!("already true");
    };
    assert!(close(odds, 21_362.0 / 189_175.0), "{odds}");
    assert!(!plays_ultra_ball(&s, &tree.root));
}

#[test]
fn ultra_ball_played_beats_ultra_ball_kept_in_a_small_deck() {
    // The test-only Draw 4 Supporter draws 4. Played, Ultra Ball leaves 7 cards (2 Riolu, 2
    // Fighting, 2 Mega Lucario ex and a Psychic Energy): 1 − 5/35 − 5/35 = 5/7. Kept, 10
    // cards with Ultra Ball among them: 11/21.
    let s = ultra_ball_before_the_shuffle(crate::cards::testing::DRAW_4_SUPPORTER, 2, 0);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &riolu_and_fighting()) else {
        panic!("already true");
    };
    assert!(close(odds, 5.0 / 7.0), "{odds}");
    assert!(plays_ultra_ball(&s, &tree.root));
}

/// The options of the first decision with options along the line (the best option followed).
pub(super) fn first_options(step: &LineStep) -> &[LineOption] {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => first_options(next),
        LineStep::Options { options, .. } => options,
        LineStep::Chance { .. } | LineStep::End { .. } => panic!("no options before {step:?}"),
    }
}

/// An option as its play, its card and its odds.
pub(super) fn option_words(option: &LineOption) -> (OptionPlay, &str, f64) {
    (option.play, option.print.as_str(), option.odds)
}

#[test]
fn ultra_ball_played_and_kept_are_both_options_with_their_odds_the_better_first() {
    // As `ultra_ball_played_beats_ultra_ball_kept_in_a_small_deck`: played 5/7, kept 11/21.
    let s = ultra_ball_before_the_shuffle(crate::cards::testing::DRAW_4_SUPPORTER, 2, 0);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &riolu_and_fighting()) else {
        panic!("already true");
    };
    let options: Vec<_> = first_options(&tree.root).iter().map(option_words).collect();
    assert_eq!(options.len(), 2, "{options:?}");
    assert_eq!(options[0].0, OptionPlay::Play);
    assert_eq!(options[0].1, ULTRA_BALL);
    assert!(close(options[0].2, 5.0 / 7.0), "{options:?}");
    assert_eq!(options[1].0, OptionPlay::Keep);
    assert_eq!(options[1].1, ULTRA_BALL);
    assert!(close(options[1].2, 11.0 / 21.0), "{options:?}");
    assert!(close(odds, 5.0 / 7.0));
    // The played option's line starts by playing it; the kept one's doesn't.
    let first = &first_options(&tree.root)[0];
    assert!(plays_ultra_ball(&s, &first.line));
}

#[test]
fn on_the_kept_boards_with_a_shuffle_and_draw_supporter_the_line_rules_give_the_kept_odds() {
    // The kept small boards after a first search whose best line plays Lillie's Determination
    // or the test-only Draw 4 Supporter (rules 3 and 4). "kit cards" is left out: its best line
    // plays the Supporter that draws until 6, a shape no line rule covers yet (a missed line).
    // "blank Items before Lillie's" is left out since #119: its Blank Items have no card file,
    // so they go back with the shuffle where the reference plays them (accepted missed lines).
    let boards: [(&str, &[&str]); 7] = [
        ("Lillie's draw", &["Riolu"]),
        ("Lillie's draw", &["Meowth ex"]),
        ("Lillie's draw with Ultra Ball", &["Riolu"]),
        ("Lillie's draw with Ultra Ball", &["Meowth ex"]),
        ("Lillie's or Draw 4 in hand", &["Makuhita"]),
        ("Lillie's with Pad, Gong and Ultra Ball", &["Riolu", "Solrock"]),
        ("Draw 4 near an empty deck", &["Riolu", "Solrock", "Makuhita"]),
    ];
    for (name, names) in boards {
        let s = (super::small_boards::board(name).build)();
        let goal = all_in_hand(names);
        let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
            panic!("{name} {names:?}: already true");
        };
        let kept = super::small_boards::kept_odds(name, names);
        assert!(close(odds, kept), "{name} {names:?}: {odds} vs the kept {kept}");
    }
}

/// The deck of "Lillie's or Draw 4 in hand" (`small_boards.rs`), going second after a Poké
/// Pad that found nothing, with `hand` (Riolu Active, Poké Pad played first).
fn lillies_or_draw_4_with(hand: [&str; 7]) -> Session<'static> {
    lillies_or_draws_4_with(crate::cards::testing::DRAW_4_SUPPORTER, hand)
}

/// As `lillies_or_draw_4_with`, with `draws_4` (Draw 4 Supporter or Judge) in its place.
fn lillies_or_draws_4_with(draws_4: &str, hand: [&str; 7]) -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 2),
        (MAKUHITA, 3),
        (FIGHTING, 10),
        (LILLIES_DETERMINATION, 2),
        (draws_4, 2),
        (MEOWTH_EX, 1),
        (POKE_PAD, 2),
    ]);
    let prizes = [MAKUHITA, FIGHTING, FIGHTING, FIGHTING, POKE_PAD, RIOLU];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    s
}

/// The prints of the Supporters the answer's line plays, in order, up to its first draw.
fn supporters_played(s: &Session<'static>, tree: &LineStep) -> Vec<String> {
    let mut at = s.clone();
    let mut played = Vec::new();
    let mut step = tree;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                if let Command::PlayCard { card } = command {
                    let print = at.state().print_of(*card).unwrap().to_string();
                    if at.card(*card).unwrap().trainer.as_deref() == Some("Supporter") {
                        played.push(print);
                    }
                }
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                at.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { .. } | LineStep::End { .. } => return played,
        }
    }
}

#[test]
fn of_two_shuffle_and_draw_supporters_in_hand_the_line_plays_the_one_that_draws_more() {
    // "Makuhita in hand", Draw 4 Supporter before Lillie's Determination in the hand: Lillie's
    // draws 8 (6 prizes), the first 4 of which are Draw 4's whole draw (rule 7). The kept odds
    // of "Lillie's or Draw 4 in hand", the same board in another order.
    let draw_4 = crate::cards::testing::DRAW_4_SUPPORTER;
    let s = lillies_or_draw_4_with([
        RIOLU,
        POKE_PAD,
        draw_4,
        LILLIES_DETERMINATION,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ]);
    let goal = in_hand(MAKUHITA, 1);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    let kept = super::small_boards::kept_odds("Lillie's or Draw 4 in hand", &["Makuhita"]);
    assert!(close(odds, kept), "{odds} vs the kept {kept}");
    assert_eq!(supporters_played(&s, &tree.root), [LILLIES_DETERMINATION]);
}

#[test]
fn a_search_for_a_supporter_takes_the_one_that_draws_more() {
    // "Makuhita in hand", Meowth ex in hand and no Supporter: benched, its Last-Ditch Catch
    // finds a Supporter, and takes Lillie's Determination over Draw 4 Supporter (rule 7). The
    // kept odds of "Meowth ex picks Lillie's or Draw 4".
    let s = (super::small_boards::board("Meowth ex picks Lillie's or Draw 4").build)();
    let goal = in_hand(MAKUHITA, 1);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    let kept = super::small_boards::kept_odds("Meowth ex picks Lillie's or Draw 4", &["Makuhita"]);
    assert!(close(odds, kept), "{odds} vs the kept {kept}");
    assert_eq!(supporters_played(&s, &tree.root), [LILLIES_DETERMINATION]);
}

#[test]
fn between_lillies_determination_and_judge_the_line_plays_lillies() {
    // "Makuhita in hand", Judge before Lillie's Determination in the hand. Judge draws 4 (and
    // the passive opponent shuffles and draws 4, which no In hand goal reads); Lillie's draws
    // 8 (rule 7). The deck is "Lillie's or Draw 4 in hand"'s with Judge for Draw 4, a dead
    // card either way once Lillie's is played: its kept odds.
    const JUDGE: &str = "POR-76";
    let s = lillies_or_draws_4_with(
        JUDGE,
        [
            RIOLU,
            POKE_PAD,
            JUDGE,
            LILLIES_DETERMINATION,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ],
    );
    let goal = in_hand(MAKUHITA, 1);
    let GoalAnswer::Odds { odds, tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    let kept = super::small_boards::kept_odds("Lillie's or Draw 4 in hand", &["Makuhita"]);
    assert!(close(odds, kept), "{odds} vs the kept {kept}");
    assert_eq!(supporters_played(&s, &tree.root), [LILLIES_DETERMINATION]);
}

#[test]
fn lillies_determination_and_judge_both_reach_the_tree_with_their_odds() {
    // The board of `between_lillies_determination_and_judge_the_line_plays_lillies`. Lillie's:
    // the kept odds. Judge: the reference search's odds on the same board with a Basic
    // Fighting Energy for Lillie's in the hand, where Judge is the only Supporter to play.
    const JUDGE: &str = "POR-76";
    let hand = |supporter| [RIOLU, POKE_PAD, JUDGE, supporter, FIGHTING, FIGHTING, FIGHTING];
    let s = lillies_or_draws_4_with(JUDGE, hand(LILLIES_DETERMINATION));
    let goal = in_hand(MAKUHITA, 1);
    let GoalAnswer::Odds { tree, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    let lillies = super::small_boards::kept_odds("Lillie's or Draw 4 in hand", &["Makuhita"]);
    let judge_only = lillies_or_draws_4_with(JUDGE, hand(FIGHTING));
    let record = judge_only.record().clone();
    let (reference, _) = crate::solver::line_tree_with(
        cards(),
        &record,
        record.main_line_end(),
        &goal,
        Horizon::ThisTurn,
        SpeedUps::ALL,
        Expand::SHOWN,
    )
    .unwrap();
    let GoalAnswer::Odds { odds: judge, .. } = reference else {
        panic!("already true");
    };
    let options: Vec<_> = first_options(&tree.root).iter().map(option_words).collect();
    assert_eq!(options.len(), 2, "{options:?}");
    assert_eq!(
        (options[0].0, options[0].1),
        (OptionPlay::Play, LILLIES_DETERMINATION)
    );
    assert!(close(options[0].2, lillies), "{options:?} vs {lillies}");
    assert_eq!((options[1].0, options[1].1), (OptionPlay::Play, JUDGE));
    assert!(close(options[1].2, judge), "{options:?} vs {judge}");
    assert!(judge < lillies);
}

#[test]
fn a_draws_groups_are_named_by_their_outs() {
    // "Riolu in hand" on `lillies_the_only_way`: Lillie's Determination draws 8 of 50, with 2
    // Riolu and 2 searches that find it (Poké Pad, Fighting Gong). Two groups reach: a Riolu
    // drawn, 1 − C(48,8)/C(50,8); no Riolu but a search, (C(48,8) − C(46,8))/C(50,8). The
    // rest (neither) has no way.
    let c = |n: u64, k: u64| (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64);
    let riolu = 1.0 - c(48, 8) / c(50, 8);
    let search = (c(48, 8) - c(46, 8)) / c(50, 8);
    let s = lillies_the_only_way();
    let GoalAnswer::Odds { tree, .. } = answer(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    let LineStep::Command { next, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let LineStep::Chance { outcomes, no_way, .. } = &**next else {
        panic!("{next:?}");
    };
    let named: Vec<_> = outcomes
        .iter()
        .map(|o| (o.group.clone().expect("a draw group has its name"), o.chance))
        .collect();
    let cards = |search: bool| {
        vec![GroupCards {
            count: 1,
            prints: vec![RIOLU.to_string()],
            search,
            one_of: false,
            thinnable: false,
        }]
    };
    assert_eq!(named.len(), 2, "{named:?}");
    assert_eq!(named[0].0, cards(false));
    assert!(close(named[0].1, riolu), "{named:?} vs {riolu}");
    assert_eq!(named[1].0, cards(true));
    assert!(close(named[1].1, search), "{named:?} vs {search}");
    assert!(close(no_way.unwrap().chance, c(46, 8) / c(50, 8)));
    // The cards of each example hand its name counts: the Riolu, or the search; never the
    // Psychic Energy filling the hand.
    let Outcome::Cards(hand) = &outcomes[0].outcome else {
        unreachable!()
    };
    assert!(hand.contains(&RIOLU.to_string()));
    assert_eq!(outcomes[0].named.as_deref(), Some(&[RIOLU.to_string()][..]));
    let named = outcomes[1].named.clone().expect("the cards its name counts");
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(
        [POKE_PAD, FIGHTING_GONG].contains(&named[0].as_str()),
        "{named:?}"
    );
    let Outcome::Cards(hand) = &outcomes[1].outcome else {
        unreachable!()
    };
    assert!(hand.contains(&named[0]));
}

#[test]
fn the_web_fixtures_of_a_search_picking_between_supporters_are_current() {
    // `solver-meowth-board.json` and `solver-meowth-answer.json`: the web's line tree tests.
    // "Makuhita in hand" on "Meowth ex picks Lillie's or Draw 4": Meowth ex's search takes
    // either Supporter, two options of the search being answered.
    let s = (super::small_boards::board("Meowth ex picks Lillie's or Draw 4").build)();
    let answer = answer(&s, &in_hand(MAKUHITA, 1));
    let GoalAnswer::Odds { tree, .. } = &answer else {
        panic!("already true");
    };
    let options = first_options(&tree.root);
    assert_eq!(options.len(), 2, "{options:?}");
    assert!(options.iter().all(|o| o.play == OptionPlay::Take), "{options:?}");
    fixture("solver-meowth-board.json", s.record().to_json());
    fixture(
        "solver-meowth-answer.json",
        serde_json::to_string(&answer).unwrap(),
    );
}

#[test]
fn an_in_hand_or_goal_is_answered_through_a_draw() {
    // "Riolu or Solrock in hand" (M6b 14: the draw groups read the needs of the alternative's
    // ways, so an `or` no longer leaves a draw unvalued). After a Poké Pad that found nothing
    // (a Riolu and 5 Psychic Energy prized) and the turn's Energy attached: Lillie's
    // Determination and 4 Psychic Energy in hand, no search. Lillie's shuffles the 4 Energy in
    // and draws 8 of 50 with 2 Riolu and 2 Solrock: any of the four reaches the goal,
    // 1 − C(46,8)/C(50,8) = 1 − (42·41·40·39)/(50·49·48·47).
    let closed_form = 1.0 - (42.0 * 41.0 * 40.0 * 39.0) / (50.0 * 49.0 * 48.0 * 47.0);
    let deck = contents(&[
        (MAKUHITA, 1),
        (POKE_PAD, 1),
        (LILLIES_DETERMINATION, 1),
        (RIOLU, 3),
        (SOLROCK, 2),
        (PSYCHIC, 52),
    ]);
    let hand = [
        MAKUHITA,
        POKE_PAD,
        LILLIES_DETERMINATION,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card: energy, onto }).unwrap();
    assert_eq!(s.state().players[0].deck.size(), 46);
    let goal = Goal::Or {
        parts: vec![in_hand(RIOLU, 1), in_hand(SOLROCK, 1)],
    };
    let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn a_draw_group_chooses_again_among_the_or_alternatives() {
    // "Hariyama or Basic Fighting Energy in hand" (M6b 15: each draw group chooses again among
    // the goal's `or` alternatives). After a Poké Pad that found nothing, Solrock Active, the
    // Draw 4 Supporter and 5 Psychic Energy in hand; the deck holds a Poké Pad (it finds
    // Hariyama, not the Energy), a Fighting Gong (the Energy, not Hariyama: a Stage 1), the
    // Hariyama, the Energy and a Psychic Energy. The turn's Energy attached, the Supporter
    // shuffles 4 Psychic Energy in and draws 4 of 9: any of the four cards reaches the goal
    // when the line goes for whichever alternative the hand can get, 1 − C(5,4)/C(9,4) =
    // 121/126. A line that went for one alternative before the draw misses the hands with
    // only the other's search: 1 − C(6,4)/C(9,4) = 111/126.
    let deck = contents(&[
        (SOLROCK, 1),
        (POKE_PAD, 2),
        (DRAW_4_SUPPORTER, 1),
        (HARIYAMA, 1),
        (FIGHTING, 1),
        (FIGHTING_GONG, 1),
        (PSYCHIC, 12),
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
    let prizes = [PSYCHIC; 6];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 5);
    let goal = Goal::Or {
        parts: vec![in_hand(HARIYAMA, 1), in_hand(FIGHTING, 1)],
    };
    let closed_form = 121.0 / 126.0;
    let reference = super::draw_before_shuffle::reference(&s, &goal);
    assert!(
        close(reference, closed_form),
        "reference {reference} vs {closed_form}"
    );
    let GoalAnswer::Odds { odds, .. } = answer(&s, &goal) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn on_the_kept_small_boards_an_or_of_the_goal_cards_is_never_above_the_reference_search() {
    // Soundness of choosing again (M6b 15): for each kept goal of two or more names, "any of
    // them in hand". A line's odds are never above best play, so the line rules are never
    // above the reference search, whichever alternative each draw group goes for. Below is a
    // missed line, listed in `missed-lines.json`.
    use crate::solver::missed_lines::{self, MissedLine, Source};
    let mut found = Vec::new();
    for kept in super::small_boards::kept_list() {
        if kept.goal.len() < 2 {
            continue;
        }
        let b = super::small_boards::board(&kept.board);
        let s = (b.build)();
        let goal = Goal::Or {
            parts: kept
                .goal
                .iter()
                .map(|n| Goal::InHand {
                    cards: CardGroup {
                        names: vec![n.clone()],
                        prints: Vec::new(),
                    },
                    at_least: 1,
                })
                .collect(),
        };
        let record = s.record().clone();
        let (reference, _) = crate::solver::odds_within(
            cards(),
            &record,
            record.main_line_end(),
            &goal,
            Horizon::ThisTurn,
            SpeedUps::ALL,
            200_000,
        )
        .unwrap_or_else(|e| panic!("{} {:?}: {e:?}", kept.board, kept.goal));
        let crate::solver::GoalOdds::Odds { odds: reference } = reference else {
            continue;
        };
        let odds = match rules_attempt(&question(&record, &goal), u64::MAX).unwrap() {
            Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                ..
            } => odds,
            Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                ..
            } => continue,
            other => panic!("{} {:?}: {other:?}", kept.board, kept.goal),
        };
        println!(
            "{} {:?} (or): line rules {odds}, reference {reference}",
            kept.board, kept.goal
        );
        assert!(
            odds <= reference + 1e-9,
            "{} {:?} (or): {odds} above the reference's {reference}",
            kept.board,
            kept.goal
        );
        if odds < reference - 1e-9 {
            found.push(MissedLine {
                source: Source::SmallBoard {
                    board: kept.board.clone(),
                },
                goal: kept.goal.clone(),
                or: true,
                solver_odds: odds,
                reference_odds: Some(reference),
                better_line: None,
                state: Default::default(),
                note: None,
            });
        }
    }
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), missed_lines::PATH);
    let owns = |m: &MissedLine| matches!(m.source, Source::SmallBoard { .. }) && m.or;
    missed_lines::check_file(&path, owns, &found);
}
