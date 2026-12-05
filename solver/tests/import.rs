//! Live log import over the real logs in `tests/fixtures/live/`.

use std::collections::BTreeMap;

use porytools_solver::game::{self, ActionKind, ChangeKind, action::EndReason};
use porytools_solver::import::{self, Answer, ImportInput, Pick, PlayedPrints};

mod common;
use common::{answer_all, cards, decklist, line_of, read};

const LOG: &str = "tests/fixtures/live/flead-nszoro.txt";
/// The decklist the owner played in that game.
const DECK: &str = "tests/fixtures/live/flead-nszoro.deck.txt";

fn input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read(DECK)),
        ..Default::default()
    }
}

/// The same list with one of the four Applin swapped for TWM-126 (different text), so the
/// log can't tell which Applin was which: print questions to ask.
fn two_applin_input() -> ImportInput {
    let mut input = input();
    for (p, n) in &mut input.decklist {
        if p == "PRE-9" {
            *n = 3;
        }
    }
    input.decklist.push(("TWM-126".into(), 1));
    input
}

#[test]
fn imports_the_whole_game() {
    let log = read(LOG);
    let cards = cards();
    let r = import::import(&log, &cards, &input());
    assert_eq!(r.stop, None);
    assert!(r.unknown_cards.is_empty(), "{:?}", r.unknown_cards);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    // With the list as played, the log proves everything: no questions.
    assert!(r.questions.is_empty(), "{:?}", r.questions);
    let done = r;
    let end = game::fold(&done.record, done.record.main_line_end()).unwrap();
    let result = end.result.expect("the game ended");
    assert_eq!((result.winner, result.reason), (Some(0), EndReason::Concede));
    assert_eq!(end.players[0].prizes.len(), 1, "you took 5 prizes");
    assert_eq!(end.players[1].prizes.len(), 5, "the opponent took 1");
}

#[test]
fn a_later_line_settles_which_zorua_evolved() {
    // Two N's Zorua on the Bench, one holding Binding Mochi; "evolved N's Zorua to N's
    // Zoroark ex" doesn't say which. Later the Active Zorua's Scratch lists Binding Mochi and
    // its Knock Out discards it, so the one that evolved had no Mochi: no question.
    let log = read(LOG);
    let r = import::import(&log, &cards(), &input());
    let evolve_line = line_of(
        &log,
        "Opponent evolved N's Zorua to N's Zoroark ex on the Bench.",
        1,
    );
    assert!(r.questions.iter().all(|q| q.key.line != evolve_line));

    let s = |node| game::fold(&r.record, Some(node)).unwrap();
    let evolve = r
        .record
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n.action.kind, ActionKind::Evolve { player: 1, .. }))
        .nth(1)
        .unwrap()
        .0;
    let ActionKind::Evolve { onto, .. } = r.record.nodes[evolve].action.kind else {
        unreachable!()
    };
    let before = s(evolve - 1);
    let zorua = before.players[1]
        .bench
        .iter()
        .find(|p| p.stack[0] == onto)
        .unwrap();
    assert!(zorua.attached.is_empty(), "the Zorua that evolved held nothing");
    assert!(
        before.players[1]
            .bench
            .iter()
            .any(|p| p.stack.len() == 1 && p.attached.len() == 1)
    );
}

#[test]
fn two_prints_of_a_name_are_asked() {
    // Even copies that only ever sat in your hand are asked about (owner, 2026-11-26).
    let log = read(LOG);
    let cards = cards();
    let mut input = two_applin_input();
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    assert!(!r.questions.is_empty());
    for q in &r.questions {
        assert_eq!(q.prompt, "Which Applin was it?", "{q:?}");
        assert_eq!(
            q.options,
            vec![Pick::Print("PRE-9".into()), Pick::Print("TWM-126".into())]
        );
    }
    input.answers = answer_all(&r);
    let done = import::import(&log, &cards, &input);
    assert!(done.questions.is_empty());
    assert!(game::check(&done.record).is_empty());
}

#[test]
fn an_answer_can_settle_later_questions() {
    // If your opening Applin was the one TWM-126 in the list, every later Applin was PRE-9.
    let log = read(LOG);
    let cards = cards();
    let mut input = two_applin_input();
    let first = import::import(&log, &cards, &input).questions[0].clone();
    input.answers = vec![Answer {
        key: first.key,
        pick: Pick::Print("TWM-126".into()),
    }];
    let r = import::import(&log, &cards, &input);
    assert!(r.questions.is_empty(), "{:?}", r.questions);
    assert!(game::check(&r.record).is_empty());
}

#[test]
fn known_prizes_make_your_deck_known() {
    // The log shows you taking five prizes; fill in the sixth (never seen). With all six
    // known, your searches record what you saw, and the fold checks every draw.
    let log = read(LOG);
    let cards = cards();
    let mut input = input();
    input.prizes = vec!["MEG-130".into()];
    let r = import::import(&log, &cards, &input);
    input.answers = answer_all(&r);
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    let looks: Vec<_> = r
        .record
        .nodes
        .iter()
        .flat_map(|n| &n.action.changes)
        .filter_map(|c| match &c.kind {
            ChangeKind::LookAtDeck { contents, .. } => Some(contents.is_some()),
            _ => None,
        })
        .collect();
    assert!(!looks.is_empty() && looks.iter().all(|&known| known));

    // A prize that can't be right: a card the log shows you holding all copies of.
    input.prizes = vec!["TEF-24".into()]; // the list's only Rabsca, which you evolved into
    let r = import::import(&log, &cards, &input);
    let stop = r.stop.expect("contradiction");
    assert!(stop.message.contains("Rabsca"), "{stop:?}");
}

#[test]
fn unreadable_lines_stop_the_import_there() {
    let log = read(LOG).replace("Player played Rellor to the Bench.", "Player did something new.");
    let r = import::import(&log, &cards(), &input());
    let stop = r.stop.expect("stopped");
    assert_eq!(stop.line, line_of(&log, "Player did something new.", 0));
    assert!(stop.hard);
    assert!(!r.record.nodes.is_empty(), "the game up to there");
    assert!(game::check(&r.record).is_empty());
}

#[test]
fn the_log_must_fit_your_decklist() {
    let log = read(LOG);
    let cards = cards();
    let mut input = input();
    input.decklist.retain(|(p, _)| p != "TEF-24");
    let stop = import::import(&log, &cards, &input).stop.expect("stopped");
    assert_eq!(stop.message, "Your log shows Rabsca, but your decklist has none");

    let mut input = self::input();
    for (p, n) in &mut input.decklist {
        if p == "MEE-1" {
            *n = 2; // three Basic Grass Energy are out at once on your last turn
        }
    }
    let stop = import::import(&log, &cards, &input).stop.expect("stopped");
    assert_eq!(
        stop.message,
        "Your log shows 3 Basic Grass Energy at once, but your decklist has 2"
    );
}

#[test]
fn recognizes_live_logs() {
    assert!(import::log::looks_like_live_log(&read(LOG)));
    assert!(!import::log::looks_like_live_log(
        "{\"format\": \"porytools-game\"}"
    ));
}

#[test]
fn the_prize_question_offers_what_the_game_allows() {
    let log = read(LOG);
    let cards = cards();
    let mut input = input();
    let q = import::prize_question(&log, &cards, &input);
    assert_eq!(q.taken.len(), 5, "{:?}", q.taken);
    let count =
        |q: &import::PrizeQuestion, p: &str| q.options.iter().find(|(o, _)| o == p).map_or(0, |(_, n)| *n);
    // One unknown prize; the list's only Rabsca was in play, so it can't be it.
    assert_eq!(count(&q, "TEF-24"), 0);
    assert_eq!(count(&q, "MEG-130"), 1);
    assert!(q.options.iter().all(|(_, n)| *n == 1));
    // Every option imports with no stop.
    for (p, _) in &q.options {
        input.prizes = vec![p.clone()];
        let r = import::import(&log, &cards, &input);
        assert_eq!(r.stop, None, "{p}");
    }
    // All six known: nothing left to ask.
    input.prizes = vec!["MEG-130".into()];
    assert!(import::prize_question(&log, &cards, &input).options.is_empty());
}

const LUCARIO_LOG: &str = "tests/fixtures/live/mlucario-ceruledge.txt";
/// The decklist the owner played in that game.
const LUCARIO_DECK: &str = "tests/fixtures/live/mlucario-ceruledge.deck.txt";

fn lucario_input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read(LUCARIO_DECK)),
        ..Default::default()
    }
}

#[test]
fn imports_the_lucario_game() {
    // Retreat Costs, Explorer's Guidance's discards from the top, Wally's Compassion's heal
    // and Energy to the hand.
    let log = read(LUCARIO_LOG);
    let cards = cards();
    let mut input = lucario_input();
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    // Two Mega Lucario ex on the Bench: which one got the Energy, and which was promoted,
    // aren't in the log.
    let board: Vec<_> = r
        .questions
        .iter()
        .filter(|q| q.prompt.contains("Mega Lucario ex"))
        .map(|q| q.key.line)
        .collect();
    assert_eq!(
        board,
        vec![
            line_of(
                &log,
                "Player attached Basic Fighting Energy to Mega Lucario ex on the Bench.",
                1
            ),
            line_of(&log, "Player's Mega Lucario ex is now in the Active Spot.", 1),
        ]
    );
    input.answers = answer_all(&r);
    let done = import::import(&log, &cards, &input);
    assert!(done.questions.is_empty(), "{:?}", done.questions);
    let end = game::fold(&done.record, done.record.main_line_end()).unwrap();
    let result = end.result.expect("the game ended");
    assert_eq!((result.winner, result.reason), (Some(0), EndReason::Concede));
    assert_eq!(end.players[0].prizes.len(), 2, "you took 4 prizes");
    assert_eq!(end.players[1].prizes.len(), 3, "the opponent took 3");
}

#[test]
fn the_opponents_prints_are_asked_once_up_front() {
    // Four Charcadet copies, each with all five prints open: one prints question first.
    // Drilbur has a print question for one copy only, so it isn't asked up front.
    let log = read(LUCARIO_LOG);
    let cards = cards();
    let mut input = lucario_input();
    let r = import::import(&log, &cards, &input);
    let charcadet: Vec<_> = r
        .questions
        .iter()
        .filter(|q| q.prompt == "Which Charcadet was it?")
        .map(|q| q.key.clone())
        .collect();
    assert_eq!(charcadet.len(), 4);
    assert_eq!(r.prints.len(), 1, "{:?}", r.prints);
    let q = &r.prints[0];
    assert_eq!(q.prompt, "Which Charcadet prints did the opponent play?");
    assert_eq!(q.options, ["SCR-29", "SSP-32", "SSP-33", "PFL-19", "PBL-11"]);
    assert_eq!(q.covers, charcadet);

    // One print settles every copy.
    input.played = vec![PlayedPrints {
        name: "Charcadet".into(),
        prints: vec!["SSP-32".into()],
    }];
    let one = import::import(&log, &cards, &input);
    assert_eq!(one.stop, None);
    assert!(one.prints.is_empty());
    assert!(one.questions.iter().all(|q| !q.prompt.contains("Charcadet")));
    assert_eq!(one.questions.len(), r.questions.len() - 4);

    // Two: each copy is still asked, but only between them.
    input.played[0].prints = vec!["SCR-29".into(), "PFL-19".into()];
    let two = import::import(&log, &cards, &input);
    assert!(two.prints.is_empty());
    let asked: Vec<_> = two
        .questions
        .iter()
        .filter(|q| q.prompt == "Which Charcadet was it?")
        .collect();
    assert_eq!(asked.len(), 4);
    assert!(
        asked
            .iter()
            .all(|q| q.options == [Pick::Print("SCR-29".into()), Pick::Print("PFL-19".into())])
    );
    assert_eq!(
        asked.iter().map(|q| q.key.clone()).collect::<Vec<_>>(),
        charcadet,
        "the keys don't move"
    );
}

#[test]
fn a_win_by_no_benched_pokemon_ends_the_game() {
    // ptcgl-game: Dragapult ex Knocks Out the player's Dipplin, then their Rellor, with
    // nothing on the Bench: "Knocked Out with no Benched Pokémon. Opponent wins."
    let log = read("tests/fixtures/live/ptcgl-game.txt");
    let cards = cards();
    let mut input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/ptcgl-game.deck.txt")),
        ..Default::default()
    };
    let r = import::import(&log, &cards, &input);
    input.answers = answer_all(&r);
    let r = import::import(&log, &cards, &input);
    assert_eq!(r.stop, None);
    let last = &r.record.nodes.last().unwrap().action.kind;
    assert!(
        matches!(
            last,
            ActionKind::EndGame {
                winner: Some(1),
                reason: EndReason::NoPokemon
            }
        ),
        "{last:?}"
    );
    assert_eq!(game::check(&r.record), vec![]);
}

#[test]
fn no_real_log_gives_a_player_more_than_4_of_a_name() {
    // A deck has at most 4 cards of one name, Basic Energy aside. Copies of different prints
    // are different cards, and so are copies known at once, so per name a player had at
    // least the sum, over its prints, of the most of that print known at once (after any
    // change: a mulligan shows a hand and shuffles it back in one action). Every real log,
    // every question answered with the record's pick.
    let cards = cards();
    let mut logs: Vec<String> = std::fs::read_dir("tests/fixtures/live")
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|f| f.strip_suffix(".deck.txt").map(str::to_string))
        .collect();
    logs.sort();
    for name in logs {
        let log = read(&format!("tests/fixtures/live/{name}.txt"));
        let mut input = ImportInput {
            decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
            ..Default::default()
        };
        let r = import::import(&log, &cards, &input);
        input.answers = answer_all(&r);
        let record = import::import(&log, &cards, &input).record;
        let mut most: BTreeMap<(u8, String), usize> = BTreeMap::new();
        let mut state = game::fold(&record, None).unwrap();
        for (node, n) in record.nodes.iter().enumerate() {
            for c in 1..=n.action.changes.len() {
                let mut part = (*n.action).clone();
                part.changes.truncate(c);
                let mut s = state.clone();
                // A part of an action can leave the table between steps: only its cards count.
                let _ = game::fold::apply_action(&mut s, node, &std::sync::Arc::new(part));
                let mut now: BTreeMap<(u8, String), usize> = BTreeMap::new();
                for info in s.cards.values() {
                    if let Some(print) = &info.card {
                        *now.entry((info.owner, print.clone())).or_default() += 1;
                    }
                }
                for (k, n) in now {
                    let m = most.entry(k).or_default();
                    *m = (*m).max(n);
                }
            }
            game::fold::apply_action(&mut state, node, &n.action).unwrap();
        }
        let mut by_name: BTreeMap<(u8, String), usize> = BTreeMap::new();
        for ((player, print), n) in most {
            let card = cards.of_print(&print).unwrap();
            if !card.basic {
                *by_name.entry((player, card.name.clone())).or_default() += n;
            }
        }
        for ((player, card), n) in by_name {
            assert!(n <= 4, "{name}: player {player} had {n} {card}");
        }
    }
}

const DHELMISE: &str = "tests/fixtures/live/dhelmise-dipplin.txt";

fn dhelmise_input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read("tests/fixtures/live/dhelmise-dipplin.deck.txt")),
        ..Default::default()
    }
}

/// "ZeeZelly played Prism Tower." with Prism Tower in the Stadium spot: a Stadium with that
/// name can't be played while it's in play, so this is using the Stadium in play. Its lines
/// (discard Gwynn and Ultra Ball, draw Telepathic Psychic Energy) are placed from the card's
/// text, though the importer's table doesn't know Prism Tower.
#[test]
fn played_with_the_stadium_in_play_is_using_it() {
    let log = read(DHELMISE);
    let r = import::import(&log, &cards(), &dhelmise_input());
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    assert_eq!(r.unknown_cards, ["Prism Tower"]);
    // The log's only Stadium use.
    let uses: Vec<usize> = (0..r.record.nodes.len())
        .filter(|&i| matches!(r.record.nodes[i].action.kind, ActionKind::UseStadium { .. }))
        .collect();
    let [node] = uses[..] else {
        panic!("{uses:?}");
    };
    let ActionKind::UseStadium { player, card } = r.record.nodes[node].action.kind else {
        unreachable!()
    };
    assert_eq!(player, 0);
    let (before, after) = (
        game::fold(&r.record, Some(node - 1)).unwrap(),
        game::fold(&r.record, Some(node)).unwrap(),
    );
    assert_eq!(before.stadium, [card]);
    assert_eq!(after.stadium, [card]);
    let cards = cards();
    let names = |s: &game::State, ids: &[u32]| {
        let mut v: Vec<String> = ids
            .iter()
            .map(|&id| cards.of_print(s.print_of(id).unwrap()).unwrap().name.clone())
            .collect();
        v.sort();
        v
    };
    let new = |was: &[u32], now: &[u32]| {
        now.iter()
            .copied()
            .filter(|id| !was.contains(id))
            .collect::<Vec<_>>()
    };
    let (b, a) = (&before.players[0], &after.players[0]);
    assert_eq!(
        names(&after, &new(&b.discard, &a.discard)),
        ["Gwynn", "Ultra Ball"]
    );
    assert_eq!(
        names(&after, &new(&b.hand, &a.hand)),
        ["Telepathic Psychic Energy"]
    );
    assert_eq!(a.hand.len(), b.hand.len() - 1);
}

/// The same log with Prism Tower's draw changed to Dudunsparce ex (the only copy is already in
/// the discard pile), so the line can't fit. Prism Tower isn't in the importer's table, and
/// no earlier pick can fix what an unknown card did, so the import stops right there and
/// names the card, rather than searching every earlier pick until it runs out of passes.
#[test]
fn an_unknown_card_that_breaks_a_line_stops_the_import_there() {
    let log = read(DHELMISE).replacen(
        "- ZeeZelly drew Telepathic Psychic Energy.\nZeeZelly played Poké Pad.",
        "- ZeeZelly drew Dudunsparce ex.\nZeeZelly played Poké Pad.",
        1,
    );
    assert!(log.contains("drew Dudunsparce ex."));
    let r = import::import(&log, &cards(), &dhelmise_input());
    let stop = r.stop.expect("stops at the unknown card");
    assert_eq!(stop.line, line_of(&log, "ZeeZelly played Prism Tower.", 0));
    assert!(stop.hard, "no search past it: {stop:?}");
    assert!(stop.message.contains("Prism Tower"), "{}", stop.message);
    assert!(!stop.message.contains("gave up"), "{}", stop.message);
    assert_eq!(r.unknown_cards, ["Prism Tower"]);
}
