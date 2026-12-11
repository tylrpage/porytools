//! The line rules on a real node of a real Live game (ticket M6a 05, `docs/solver.md`, "Line
//! rules and draw groups"): node 44 of the Lucario sample, your turn 4 after the draw, with
//! the prizes the log doesn't name counted as in the deck (owner, 2026-11-30). Its table for
//! the owner's review prints on request:
//! `cargo test --release --test solver_line_rules -- --ignored --nocapture`.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{ChanceKind, Command, Pause, Session};
use porytools_solver::game;
use porytools_solver::game::Record;
use porytools_solver::solver::{
    Attempt, ChanceStep, Expand, Goal, GoalAnswer, GroupCards, Horizon, LineOption, LineStep, LineTree,
    OptionPlay, Question, SpeedUps, Thinning, rules_attempt, rules_table,
};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

const GAME: &str = "mlucario-ceruledge";
const NODE: usize = 44;

/// The tests' own position cap (a copy of `common::report::TEST_CAP`). Node 44
/// takes 30,782 positions in 1.3 s, native and WASM alike.
const TEST_CAP: u64 = 500_000;

fn question<'a>(cards: &'a Cards, record: &'a Record, goal: &'a Goal) -> Question<'a> {
    Question {
        cards,
        record,
        node: Some(NODE),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::All,
    }
}

/// The name of the card a command plays or uses ("bench Meowth ex"), from the session.
fn words(s: &Session, command: &Command) -> Option<String> {
    let (verb, id) = match command {
        Command::PlayCard { card } => ("play", *card),
        Command::PlayBasic { card } => ("bench", *card),
        Command::UseAbility { pokemon } => ("use", *pokemon),
        _ => return None,
    };
    Some(format!("{verb} {}", s.card(id)?.name))
}

/// The line's commands up to its first draw, in words, and the session there.
fn line_to_the_draw<'a>(s: &Session<'a>, mut step: &'a LineStep) -> (Vec<String>, Session<'a>, &'a LineStep) {
    let mut s = s.clone();
    let mut plays = Vec::new();
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                plays.extend(words(&s, command));
                s.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                s.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { .. } | LineStep::End { .. } => return (plays, s, step),
        }
    }
}

#[test]
fn node_44_answers_within_the_cap_with_the_owners_line() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let started = Instant::now();
    let attempt = rules_attempt(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        positions,
    } = attempt
    else {
        panic!("{attempt:?}");
    };
    eprintln!("{positions} positions in {:?}", started.elapsed());
    let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
    let (plays, at, draw) = line_to_the_draw(&s, &tree.root);
    // Bench Meowth ex and take Lillie's Determination; the harmless plays and Ultra Ball (played
    // or kept); then Lillie's. Premium Power Pro, played to thin until #119, has no card file:
    // it goes back with the shuffle (owner, 2026-12-10).
    assert_eq!(
        plays.first().map(String::as_str),
        Some("bench Meowth ex"),
        "{plays:?}"
    );
    assert!(plays.iter().any(|p| p == "bench Lunatone"), "{plays:?}");
    assert!(!plays.iter().any(|p| p == "play Premium Power Pro"), "{plays:?}");
    assert_eq!(
        plays.last().map(String::as_str),
        Some("play Lillie's Determination"),
        "{plays:?}"
    );
    // Lillie's draws 8; in the groups still short, Lunar Cycle.
    let LineStep::Chance { outcomes, .. } = draw else {
        panic!("{draw:?}");
    };
    let lunar_cycle = outcomes.iter().any(|branch| {
        let mut after = at.clone();
        after.call(branch.outcome.clone()).unwrap();
        let Some(next) = &branch.next else { return false };
        let (plays, _, _) = line_to_the_draw(&after, next);
        plays.iter().any(|p| p == "use Lunatone")
    });
    assert!(lunar_cycle, "no group uses Lunar Cycle");
}

/// The options of the first decision with options along the line (the best followed).
fn first_options(step: &LineStep) -> &[LineOption] {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => first_options(next),
        LineStep::Options { options, .. } => options,
        LineStep::Chance { .. } | LineStep::End { .. } => panic!("no options before {step:?}"),
    }
}

/// Every chance step of the tree, every option followed, checked to have its groups' chances
/// sum to 1, its odds their chance-weighted sum, and its groups' names all different; how
/// many there are.
fn chance_steps_summing_to_1(step: &LineStep) -> usize {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => chance_steps_summing_to_1(next),
        LineStep::Options { odds, options } => {
            assert_eq!(*odds, options[0].odds);
            assert!(
                options.windows(2).all(|w| w[0].odds >= w[1].odds),
                "the best first"
            );
            options.iter().map(|o| chance_steps_summing_to_1(&o.line)).sum()
        }
        LineStep::Chance {
            odds,
            outcomes,
            no_way,
            ..
        } => {
            let rest = no_way.iter();
            let total =
                outcomes.iter().map(|o| o.chance).sum::<f64>() + rest.clone().map(|o| o.chance).sum::<f64>();
            assert!((total - 1.0).abs() < 1e-9, "the groups' chances sum to {total}");
            let weighted = outcomes.iter().map(|o| o.chance * o.odds).sum::<f64>()
                + rest.map(|o| o.chance * o.odds).sum::<f64>();
            assert!((weighted - odds).abs() < 1e-9, "{weighted} vs {odds}");
            let names: Vec<_> = outcomes
                .iter()
                .map(|o| o.group.clone().expect("a group's name"))
                .collect();
            for (i, name) in names.iter().enumerate() {
                assert!(!names[..i].contains(name), "two groups named {name:?}");
            }
            1 + outcomes
                .iter()
                .map(|o| chance_steps_summing_to_1(o.next.as_deref().expect("every group has its line")))
                .sum::<usize>()
        }
        LineStep::End { .. } => 0,
    }
}

/// Odds as the owner's reviewed table prints them (two decimals of a percent).
fn percent(p: f64) -> String {
    format!("{:.2}%", p * 100.0)
}

#[test]
fn node_44s_tree_has_its_options_and_groups_with_odds_the_best_first() {
    // The table the owner reviewed (ticket 06): Meowth ex takes Lillie's Determination or
    // Judge; under each, Ultra Ball played before the shuffle or kept. Since #119 Premium Power
    // Pro (no card file) isn't played to thin: 88.55% → 87.18% (Ultra Ball kept 87.16% →
    // 85.86%) under Lillie's, 52.17% → 50.09% (49.69% → 47.86%) under Judge.
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let attempt = rules_attempt(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { odds, tree, .. },
        ..
    } = attempt
    else {
        panic!("{attempt:?}");
    };
    assert_eq!(percent(odds), "87.18%");
    let name = |print: &str| cards.of_print(print).unwrap().name.clone();
    let words = |options: &[LineOption]| -> Vec<(OptionPlay, String, String)> {
        options
            .iter()
            .map(|o| (o.play, name(&o.print), percent(o.odds)))
            .collect()
    };
    let supporters = first_options(&tree.root);
    assert_eq!(
        words(supporters),
        [
            (OptionPlay::Take, "Lillie's Determination".into(), "87.18%".into()),
            (OptionPlay::Take, "Judge".into(), "50.09%".into()),
        ]
    );
    let under = |i: usize| words(first_options(&supporters[i].line));
    assert_eq!(
        under(0),
        [
            (OptionPlay::Play, "Ultra Ball".into(), "87.18%".into()),
            (OptionPlay::Keep, "Ultra Ball".into(), "85.86%".into()),
        ]
    );
    assert_eq!(
        under(1),
        [
            (OptionPlay::Play, "Ultra Ball".into(), "50.09%".into()),
            (OptionPlay::Keep, "Ultra Ball".into(), "47.86%".into()),
        ]
    );
    assert!(chance_steps_summing_to_1(&tree.root) > 4);
}

#[test]
fn an_options_own_steps_are_the_plays_made_only_because_it_was_picked() {
    // The owner's rule (2026-12-04): an option's own plays are the ones made only because it
    // was picked. Under Lillie's Determination, "play Ultra Ball" is Ultra Ball's play, its
    // discard, its search (Makuhita) and benching that Makuhita; Lillie's Determination comes
    // in the kept line too, so it is not part of that choice. Keeping Ultra Ball plays nothing
    // of its own; taking a Supporter is that one answer (both lines bench Lunatone next).
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let attempt = rules_attempt(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        ..
    } = attempt
    else {
        panic!("{attempt:?}");
    };
    let supporters = first_options(&tree.root);
    assert!(
        supporters.iter().all(|o| o.steps == 1),
        "{:?}",
        supporters.iter().map(|o| o.steps).collect::<Vec<_>>()
    );
    let ultra_ball = first_options(&supporters[0].line);
    assert_eq!(ultra_ball[0].play, OptionPlay::Play);
    assert_eq!(ultra_ball[1].play, OptionPlay::Keep);
    assert_eq!(ultra_ball[1].steps, 0);
    // Its own steps in words, from the session at the option.
    let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
    let mut at = s.clone();
    let mut step = &tree.root;
    // Up to the Ultra Ball options under Lillie's.
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                at.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } if options[0].play == OptionPlay::Take => {
                step = &options[0].line
            }
            LineStep::Options { .. } => break,
            other => panic!("{other:?}"),
        }
    }
    let mut own = Vec::new();
    let mut step = &*ultra_ball[0].line;
    for _ in 0..ultra_ball[0].steps {
        match step {
            LineStep::Command { command, next, .. } => {
                own.extend(words(&at, command));
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                own.push(format!("{} picks", picks.len()));
                at.answer(picks).unwrap();
                step = next;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        own.first().map(String::as_str),
        Some("play Ultra Ball"),
        "{own:?}"
    );
    assert_eq!(own.last().map(String::as_str), Some("bench Makuhita"), "{own:?}");
    // The next step is no longer the option's: Lillie's Determination.
    let LineStep::Command { command, .. } = step else {
        panic!("{step:?}")
    };
    assert_eq!(
        words(&at, command).as_deref(),
        Some("play Lillie's Determination")
    );
}

/// A draw entry's outs in words, each item's card names sorted ("Riolu or Solrock").
fn outs_words(cards: &Cards, group: &[GroupCards]) -> String {
    let mut items: Vec<String> = group
        .iter()
        .map(|g| {
            let mut names: Vec<String> = g
                .prints
                .iter()
                .map(|p| cards.of_print(p).unwrap().name.clone())
                .collect();
            names.sort();
            names.dedup();
            let names = names.join(" or ");
            match (g.search, g.count) {
                (true, 1) => format!("a search for {names}"),
                (true, n) => format!("{n} searches for {names}"),
                (false, 1) => names,
                (false, n) => format!("{n} {names}"),
            }
        })
        .collect();
    items.sort();
    items.join(", ")
}

#[test]
fn node_44s_lillies_draw_shows_one_entry_per_outs_and_odds() {
    // The owner's call (2026-12-04): entries named by their outs only (goal cards, searches by
    // the goal cards they find, other outs, a needed card drawn or not), merged when the outs
    // and the odds match, and two that differ only by one goal card for another read "Riolu or
    // Solrock". Lillie's draw at node 44 has only four odds: 100%, 68.95%, 26.61% and 0 (70.41%
    // and 28.14% until #119, with Premium Power Pro played to thin).
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let attempt = rules_attempt(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        ..
    } = attempt
    else {
        panic!("{attempt:?}");
    };
    let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
    let (_, _, draw) = line_to_the_draw(&s, &tree.root);
    let LineStep::Chance { outcomes, no_way, .. } = draw else {
        panic!("{draw:?}");
    };
    let mut shown: Vec<(f64, f64, String)> = outcomes
        .iter()
        .map(|o| {
            (
                o.chance * 100.0,
                o.odds * 100.0,
                outs_words(&cards, o.group.as_deref().unwrap()),
            )
        })
        .collect();
    shown.sort_by(|a, b| a.2.cmp(&b.2));
    // The odds of each, and the covered entries' chance (72.10%; 73.78% in the reviewed table,
    // a deck one card bigger now).
    let mut expected: Vec<(f64, &str)> = vec![
        (100.0, "2 searches for Riolu or Solrock"),
        (100.0, "Riolu or Solrock, a search for Riolu or Solrock"),
        (68.95, "Basic Fighting Energy, a search for Riolu or Solrock"),
        (26.61, "Basic Fighting Energy"),
        (100.0, "Riolu, Solrock"),
        (68.95, "Basic Fighting Energy, Riolu or Solrock"),
    ];
    expected.sort_by(|a, b| a.1.cmp(b.1));
    assert_eq!(shown.len(), expected.len(), "{shown:#?}");
    for ((_, odds, words), (o, w)) in shown.iter().zip(&expected) {
        assert_eq!(words, w, "{shown:#?}");
        assert!((odds - o).abs() < 0.01, "{words}: {odds}");
    }
    let covered: f64 = shown.iter().filter(|s| s.1 == 100.0).map(|s| s.0).sum();
    assert!((covered - 72.10).abs() < 0.01, "{covered}");
    let all: f64 = shown.iter().map(|s| s.0).sum::<f64>() + no_way.unwrap().chance * 100.0;
    assert!((all - 100.0).abs() < 1e-9, "{all}");
    assert!((no_way.unwrap().chance * 100.0 - 2.86).abs() < 0.01);
}

/// A test-only copy of the Lucario sample with a Basic Fighting Energy in the hand at node 44
/// for one of its two Boss's Orders (card 25, drawn on your turn 3), the decklist changed to
/// match (M6a 11).
fn with_the_energy_in_hand(record: &Record) -> Record {
    let boss = r#"{"id":25,"card":"MEG-114"}"#;
    let text = serde_json::to_string(record).unwrap();
    assert_eq!(text.matches(boss).count(), 1);
    let mut copy: Record = serde_json::from_str(&text.replace(boss, r#"{"id":25,"card":"MEE-14"}"#)).unwrap();
    let list = copy.start.players[0].deck.contents.as_mut().unwrap();
    for (print, n) in list.iter_mut() {
        match print.as_str() {
            "MEG-114" => *n -= 1,
            "MEE-14" => *n += 1,
            _ => {}
        }
    }
    copy
}

#[test]
fn node_44_with_a_basic_fighting_energy_in_hand_answers_within_the_cap() {
    let cards = cards();
    let record = with_the_energy_in_hand(&import_log(&cards, GAME));
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let started = Instant::now();
    let attempt = rules_attempt(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { odds, tree, .. },
        positions,
    } = attempt
    else {
        panic!("{attempt:?}");
    };
    eprintln!("{odds}: {positions} positions in {:?}", started.elapsed());
    // Lunar Cycle before Lillie's Determination is one of the options.
    fn uses_lunar_cycle_first(step: &LineStep) -> bool {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => uses_lunar_cycle_first(next),
            LineStep::Options { options, .. } => options
                .iter()
                .any(|o| o.play == OptionPlay::UseAbility || uses_lunar_cycle_first(&o.line)),
            LineStep::Chance { .. } | LineStep::End { .. } => false,
        }
    }
    assert!(uses_lunar_cycle_first(&tree.root));
    // Every entry has its line, those whose draw was answered from the table of draw values
    // included, with the entry's odds.
    fn every_entry_has_its_line(step: &LineStep) {
        match step {
            LineStep::Command { next, .. } | LineStep::Choice { next, .. } => every_entry_has_its_line(next),
            LineStep::Options { options, .. } => {
                options.iter().for_each(|o| every_entry_has_its_line(&o.line))
            }
            LineStep::Chance { outcomes, no_way, .. } => {
                assert!(!outcomes.is_empty() || no_way.is_some());
                for o in outcomes {
                    let next = o.next.as_ref().expect("an entry without its line");
                    assert!(
                        (next.odds() - o.odds).abs() < 1e-12,
                        "{} != {}",
                        next.odds(),
                        o.odds
                    );
                    every_entry_has_its_line(next);
                }
            }
            LineStep::End { .. } => {}
        }
    }
    every_entry_has_its_line(&tree.root);
}

#[test]
#[ignore]
fn print_node_44s_table_with_the_energy_in_hand() {
    let cards = cards();
    let record = with_the_energy_in_hand(&import_log(&cards, GAME));
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let started = Instant::now();
    let table = rules_table(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    eprintln!(
        "Node {NODE} with a Basic Fighting Energy for a Boss's Orders, \"Solrock and Riolu in hand\", this turn ({:?})
{table}",
        started.elapsed()
    );
}

#[test]
#[ignore]
fn print_node_44s_table() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let started = Instant::now();
    let table = rules_table(&question(&cards, &record, &goal), TEST_CAP).unwrap();
    eprintln!(
        "Node {NODE}, \"Solrock and Riolu in hand\", this turn ({:?})\n{table}",
        started.elapsed()
    );
}

#[test]
fn node_67_thins_with_air_balloon_and_not_gravity_mountain_on_the_way_to_unfair_stamp() {
    // Your turn 3 with Air Balloon in the hand and two Pokémon in play: playing it asks
    // which one it goes onto, which doesn't change an In hand goal (owner's report,
    // 2026-12-04: the engine refused an empty answer).
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Unfair Stamp"]);
    let question = Question {
        node: Some(67),
        ..question(&cards, &record, &goal)
    };
    let attempt = rules_attempt(&question, TEST_CAP);
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, tree, .. },
        positions,
    }) = attempt
    else {
        panic!("{attempt:?}");
    };
    eprintln!("node 67: {odds}, {positions} positions");
    let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
    let (plays, _, _) = line_to_the_draw(&s, &tree.root);
    // Gravity Mountain, a Stadium with no card file, thinned the hand before Lillie's too until
    // #119 (owner, 2026-12-10: "better that it doesn't thin when we don't know what it does").
    assert!(plays.iter().any(|p| p == "play Air Balloon"), "{plays:?}");
    assert!(!plays.iter().any(|p| p == "play Gravity Mountain"), "{plays:?}");
}

#[test]
fn node_67_lillies_groups_with_the_same_outs_are_told_apart_by_their_thinning_cards() {
    // "Unfair Stamp in hand" after Lillie's Determination: the entries that draw a Basic
    // Fighting Energy (for Lunar Cycle) and no Unfair Stamp, at different odds, differ by how
    // many of the cards drawn the line plays to thin the deck before Lunar Cycle draws (owner's
    // report, 2026-12-04): none, or 1 to 6 of Fighting Gong (its Energy spare once the hand's
    // pays for Lunar Cycle, ticket M6a 12), Poké Pad and Ultra Ball.
    let cards = cards();
    let record = import_log(&cards, GAME);
    let goal = in_hand_all(&["Unfair Stamp"]);
    let question = Question {
        node: Some(67),
        ..question(&cards, &record, &goal)
    };
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { tree, .. },
        ..
    }) = rules_attempt(&question, TEST_CAP)
    else {
        panic!("no answer");
    };
    let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
    let (plays, _, step) = line_to_the_draw(&s, &tree.root);
    assert_eq!(
        plays.last().map(String::as_str),
        Some("play Lillie's Determination")
    );
    let LineStep::Chance { outcomes, .. } = step else {
        panic!("{step:?}");
    };
    let energy = |o: &&porytools_solver::solver::ChanceBranch| {
        o.group.as_ref().is_some_and(|g| {
            g.len() == 1
                && cards
                    .of_print(&g[0].prints[0])
                    .is_some_and(|c| c.name == "Basic Fighting Energy")
        })
    };
    let mut thinning: Vec<Option<u32>> = outcomes.iter().filter(energy).map(|o| o.thinning).collect();
    thinning.sort();
    assert_eq!(
        thinning,
        [None, Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
    );
    // The thinning cards are marked in the example hand with the cards the name counts: each
    // print once, however many copies the line plays.
    for o in outcomes.iter().filter(energy) {
        let named = o.named.clone().unwrap_or_default();
        let marked = named
            .iter()
            .filter(|p| {
                cards
                    .of_print(p)
                    .is_some_and(|c| ["Fighting Gong", "Poké Pad", "Ultra Ball"].contains(&c.name.as_str()))
            })
            .count() as u32;
        let thinning = o.thinning.unwrap_or(0);
        assert!(
            (marked == 0) == (thinning == 0) && marked <= thinning,
            "{thinning} thinning, {named:?}"
        );
    }
}

/// Node 67's "Unfair Stamp in hand" at a thinning level: the odds, and the steps up to Lillie's
/// Determination's draw and that draw.
fn node_67_at(cards: &Cards, record: &Record, thinning: Thinning) -> (f64, LineTree) {
    let goal = in_hand_all(&["Unfair Stamp"]);
    let question = Question {
        node: Some(67),
        thinning,
        ..question(cards, record, &goal)
    };
    let attempt = rules_attempt(&question, TEST_CAP);
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, tree, .. },
        positions,
    }) = attempt
    else {
        panic!("{thinning:?}: {attempt:?}");
    };
    eprintln!("node 67 at {thinning:?}: {odds}, {positions} positions");
    (odds, *tree)
}

#[test]
fn node_67_at_each_thinning_level_never_above_the_level_before() {
    // The thinning option (#103): the speed-up session's by-hand switches gave 35.97% with
    // every thinning line, 35.21% with rule 5's thinning search and the thinnable classes off,
    // and 31.95% with the harmless plays before a shuffle off too. A level only drops lines.
    // Since #119 Gravity Mountain (no card file) isn't played to thin: 34.74% and 34.06%.
    let cards = cards();
    let record = import_log(&cards, GAME);
    let mut before = 1.0;
    let mut groups_before = u32::MAX;
    for (thinning, expected) in [
        (Thinning::All, 0.3474),
        (Thinning::NoSearches, 0.3406),
        (Thinning::None, 0.3195),
    ] {
        let (odds, tree) = node_67_at(&cards, &record, thinning);
        assert!((odds - expected).abs() < 0.00005, "{thinning:?}: {odds}");
        assert!(odds <= before, "{thinning:?}: {odds} above {before}");
        before = odds;
        let s = Session::at(&cards, tree.record.clone(), tree.node, Some(1), 1).unwrap();
        let (plays, _, step) = line_to_the_draw(&s, &tree.root);
        assert_eq!(
            plays.last().map(String::as_str),
            Some("play Lillie's Determination")
        );
        let LineStep::Chance { outcomes, no_way, .. } = step else {
            panic!("{step:?}");
        };
        // Below "All thinning" no thinnable card is kept apart.
        if thinning != Thinning::All {
            for o in outcomes {
                let thinnable = o.group.iter().flatten().any(|g| g.thinnable);
                assert!(!thinnable, "{thinning:?}: {o:?}");
            }
        }
        // Each level keeps fewer classes apart: the draw has no more groups than the level before.
        let count =
            outcomes.iter().map(|o| o.groups.unwrap_or(1)).sum::<u32>() + no_way.map_or(0, |n| n.count);
        eprintln!("  Lillie's draw: {count} groups");
        assert!(
            count <= groups_before,
            "{thinning:?}: {count} groups, {groups_before} before"
        );
        groups_before = count;
        // At "No thinning" no harmless play before the Supporter.
        let harmless = ["play Air Balloon"];
        let thinned = plays.iter().any(|p| harmless.contains(&p.as_str()));
        assert_eq!(thinned, thinning != Thinning::None, "{thinning:?}: {plays:?}");
    }
}

/// Node 26 as the replay counts them (from 1): your turn 1 going second, before Lillie's
/// Determination, with Fighting Gong in hand and no deck search yet (ticket M6a 09).
const NODE_26: usize = 25;

fn choose(n: u32, k: u32) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

#[test]
fn node_26_before_the_first_deck_search_reaches_riolu_unless_all_3_are_prized() {
    // "Riolu in hand": no line does better than the chance that not every unseen Riolu is
    // prized (the ceiling), and Fighting Gong gets exactly that: its search opens the Prizes
    // chance and takes a Riolu left in the deck. The closed form, from the unseen cards as
    // the player knew them: 1 - C(U - 3, 6 - 3) / C(U, 6). The reference search never
    // finished this node.
    let cards = cards();
    let record = import_log(&cards, GAME);
    let node = Some(NODE_26);
    let seen = game::project(&record, 0).unwrap();
    let known = game::as_they_knew_it(&seen, node, 0).unwrap();
    let mut s = Session::at(&cards, known, node, None, 1).unwrap();
    let state = s.state().clone();
    let gong = state.players[0]
        .hand
        .iter()
        .copied()
        .find(|&id| {
            state
                .print_of(id)
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == "Fighting Gong")
        })
        .expect("Fighting Gong in hand");
    s.submit(Command::PlayCard { card: gong }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    let ChanceKind::Prizes { count, .. } = chance.kind else {
        panic!("{:?}", chance.kind);
    };
    let unseen: u32 = chance.pool.iter().map(|(_, n)| n).sum();
    let riolus: u32 = chance
        .pool
        .iter()
        .filter(|(p, _)| cards.of_print(p).is_some_and(|c| c.name == "Riolu"))
        .map(|(_, n)| n)
        .sum();
    assert_eq!((riolus, count), (3, 6));
    let closed_form = 1.0 - choose(unseen - 3, 3) / choose(unseen, 6);

    let goal = in_hand_all(&["Riolu"]);
    let mut q = question(&cards, &record, &goal);
    q.node = node;
    let started = Instant::now();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { odds, tree, .. },
        positions,
    } = rules_attempt(&q, TEST_CAP).unwrap()
    else {
        panic!("no answer");
    };
    println!("node 26: {odds}, {positions} positions, {:?}", started.elapsed());
    assert!((odds - closed_form).abs() < 1e-9, "{odds} vs {closed_form}");
    let LineStep::Command { next, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    assert!(
        matches!(
            **next,
            LineStep::Chance {
                kind: ChanceStep::Prizes,
                ..
            }
        ),
        "{next:?}"
    );
}

/// Node 158 of the Gengar sample: 1 card left in your deck, 3 unseen cards (the log never
/// named your prizes), Hilda in hand.
const NODE_158: usize = 158;

#[test]
fn node_158_hilda_takes_nothing_with_its_first_search_so_its_energy_search_takes_enriching_energy() {
    // The one card left counts as any unseen card (owner, 2026-11-29), and the player picks
    // which of Hilda's searches takes it (owner, 2026-12-07): the Energy search, for
    // Enriching Energy.
    let cards = cards();
    let record = import_log(&cards, "alakazam-gengar");
    for names in [&["Enriching Energy"][..], &["Enriching Energy", "Dudunsparce"]] {
        let goal = in_hand_all(names);
        let mut q = question(&cards, &record, &goal);
        q.node = Some(NODE_158);
        let Attempt::Answer {
            answer: GoalAnswer::Odds {
                odds, skipped, tree, ..
            },
            ..
        } = rules_attempt(&q, TEST_CAP).unwrap()
        else {
            panic!("no answer");
        };
        assert!(skipped.is_empty(), "{skipped:?}");
        assert!(odds > 0.0, "{names:?}: {odds}");
        let mut s = Session::at(&cards, tree.record.clone(), tree.node, None, 1).unwrap();
        let mut step = &tree.root;
        let mut plays = Vec::new();
        let mut took = Vec::new();
        loop {
            match step {
                LineStep::Command { command, next, .. } => {
                    plays.extend(words(&s, command));
                    s.submit(command.clone()).unwrap();
                    step = next;
                }
                LineStep::Choice { picks, next, .. } => {
                    for pick in picks {
                        if let porytools_solver::engine::Pick::Print(p) = pick {
                            took.push(cards.of_print(p).unwrap().name.clone());
                        }
                    }
                    s.answer(picks).unwrap();
                    step = next;
                }
                LineStep::Options { options, .. } => step = &options[0].line,
                LineStep::Chance { .. } | LineStep::End { .. } => break,
            }
        }
        assert!(plays.iter().any(|p| p == "play Hilda"), "{plays:?}");
        assert_eq!(took, ["Enriching Energy"], "{names:?}");
    }
}

#[test]
fn alakazam_mirror_node_14_answers_within_the_tests_cap_at_the_default_thinning_level() {
    // "Abra in hand" at the Alakazam mirror's node 14 was Too big with every thinning line
    // (695,415 positions, M6b 39); with the thinnable classes off, "No thinning searches"
    // (the page's default, #103), it fits the tests' cap. Alakazam MEG-56's Psychic Draw
    // (M8 06) took it to 356,399 positions, within the cap raised to 500,000 with it.
    let cards = cards();
    let record = import_log(&cards, "alakazam-mirror");
    let goal = in_hand_all(&["Abra"]);
    let question = Question {
        node: Some(14),
        thinning: Thinning::NoSearches,
        ..question(&cards, &record, &goal)
    };
    let started = Instant::now();
    let attempt = rules_attempt(&question, TEST_CAP);
    let Ok(Attempt::Answer {
        answer: GoalAnswer::Odds { odds, .. },
        positions,
    }) = attempt
    else {
        panic!("{attempt:?}");
    };
    eprintln!(
        "mirror 14: {odds}, {positions} positions, {:.1} s",
        started.elapsed().as_secs_f64()
    );
    assert!(positions <= TEST_CAP);
}
