//! PTCG Live log import (`docs/live-import.md`): a Live log and your decklist → a game
//! record with no guesses in it.
//!
//! - `log` reads the sentences; `build` turns them into actions in one pass, making a
//!   choice point wherever the log allows more than one table.
//! - Here, the search: find a line of picks that fits the whole log (later lines rule out
//!   earlier picks, so this is inference forwards and backwards), then, for each choice in
//!   game order, check whether another pick also fits the whole log. If none does, the
//!   choice is settled; otherwise it's a **guess**, asked as a question. Answers fix picks
//!   and the whole thing re-runs.

pub mod build;
pub mod log;
pub mod table;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::Cards;
use crate::game::record::{Contents, FORMAT, Node, PlayerInfo, Source, Start, VERSION};
use crate::game::{Print, Record, Viewer};
use build::Point;
pub use build::{ChoiceKey, Pick, Stop};
use build::{Input, Run, Search};

/// The search gives up after this many passes over the log, counted over one whole import
/// (each pass is fast; this only guards against a log with very many independent guesses). A
/// whole real import uses up to about 13,000 (alakazam-mirror, about 0.1 s in the browser).
/// A pass on a long log takes up to about 80 µs natively, so this keeps an import that runs
/// out to about 5 s natively, well under 15 s in the browser.
const MAX_PASSES: usize = 60_000;

/// The stop message when the search runs out of passes.
const GAVE_UP: &str = "The importer gave up: this game has too many possibilities for it to check. That's a limit on our end, not a problem with your log: please use Report a problem.";

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Answer {
    pub key: ChoiceKey,
    pub pick: Pick,
}

/// What the importer needs besides the log and the card data.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportInput {
    pub decklist: Contents,
    /// The prizes you filled in: ones you didn't take (the importer adds the ones the log
    /// shows you taking itself). In any order: prizes have no positions.
    #[serde(default)]
    pub prizes: Vec<Print>,
    #[serde(default)]
    pub answers: Vec<Answer>,
    /// Answers to the opponent's prints questions, asked before the others.
    #[serde(default)]
    pub played: Vec<PlayedPrints>,
}

/// The prints of one name the opponent played, as you said: every copy of that name they
/// had was one of these.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayedPrints {
    pub name: String,
    pub prints: Vec<Print>,
}

/// Asked once, before the other questions, for an opponent's card name that would get a print
/// question for two or more copies: which prints of it they played (one or more). One print
/// settles every copy; with several, a copy is asked about only where the log can't tell, and
/// only among the picked prints.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PrintsQuestion {
    pub name: String,
    pub prompt: String,
    /// Every print that fits the whole log for at least one copy, in card data order.
    pub options: Vec<Print>,
    /// The per-copy questions it settles or narrows.
    pub covers: Vec<ChoiceKey>,
}

/// A guess: a choice that more than one pick fits.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Question {
    pub key: ChoiceKey,
    /// The Live log line it comes from.
    pub text: String,
    /// The node of the action in question: the board shows the state before it.
    pub node: usize,
    pub prompt: String,
    /// Every pick that fits the whole log (given the earlier answers).
    pub options: Vec<Pick>,
    /// The pick the record uses for now.
    pub current: Pick,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportResult {
    /// The game as far as it could be imported, with the current picks for open questions.
    pub record: Record,
    /// The guesses still open, in game order.
    pub questions: Vec<Question>,
    /// The opponent's prints questions, asked before `questions` (in game order of their
    /// first copy). None for a name already in `ImportInput.played`.
    pub prints: Vec<PrintsQuestion>,
    /// Where and why the import stopped early (an unreadable line, a contradiction).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Stop>,
    /// Cards whose effects were used but aren't in the importer's table yet.
    pub unknown_cards: Vec<String>,
}

fn answers_of(input: &ImportInput) -> BTreeMap<ChoiceKey, Pick> {
    input
        .answers
        .iter()
        .map(|a| (a.key.clone(), a.pick.clone()))
        .collect()
}

fn played_of(input: &ImportInput) -> BTreeMap<String, Vec<Print>> {
    input
        .played
        .iter()
        .map(|p| (p.name.clone(), p.prints.clone()))
        .collect()
}

pub fn import(log_text: &str, cards: &Cards, input: &ImportInput) -> ImportResult {
    let answers = answers_of(input);
    let played = played_of(input);
    let read = match log::read(log_text) {
        Ok(l) => l,
        Err(u) => {
            // Not readable at all: an empty record, and why.
            let empty = log::Log {
                names: [String::new(), String::new()],
                entries: Vec::new(),
                unreadable: None,
            };
            let inp = Input {
                log: &empty,
                cards,
                decklist: &input.decklist,
                prizes: &[],
                filled_from: 0,
                answers: &answers,
                played: &played,
            };
            let stop = Stop {
                line: u.line,
                text: u.text,
                message: u.message,
                hard: true,
            };
            return result(&build::run(&inp, &[]), input, Vec::new(), Vec::new(), Some(stop));
        }
    };
    let mut passes = 0;
    let taken = taken_prizes(&read, cards, input, &answers, &played, &mut passes);
    let Some((prizes, filled_from)) = all_prizes(cards, &input.decklist, &taken, &input.prizes) else {
        let inp = Input {
            log: &read,
            cards,
            decklist: &input.decklist,
            prizes: &[],
            filled_from: 0,
            answers: &answers,
            played: &played,
        };
        let stop = Stop {
            line: 0,
            text: String::new(),
            message: format!(
                "You took {} prizes and filled in {} more: that's more than six",
                taken.len(),
                input.prizes.len()
            ),
            hard: true,
        };
        return result(&build::run(&inp, &[]), input, Vec::new(), Vec::new(), Some(stop));
    };
    let inp = Input {
        log: &read,
        cards,
        decklist: &input.decklist,
        prizes: &prizes,
        filled_from,
        answers: &answers,
        played: &played,
    };
    let unreadable = read.unreadable.clone().map(|u| Stop {
        line: u.line,
        text: u.text,
        message: u.message,
        hard: true,
    });
    let mut search = Search::new(&inp);
    let run = match first_fit(&mut search, &[], &mut passes) {
        Ok(run) => run,
        Err(Unfit { furthest, gave_up }) => {
            let mut stop = furthest.failed.clone();
            // Our limit, not the log: never say the game doesn't fit.
            if gave_up && let Some(s) = &mut stop {
                s.message = GAVE_UP.to_string();
                return result(&furthest, input, Vec::new(), Vec::new(), stop);
            }
            // Nothing fits only because of the opponent's prints you picked: say so.
            let unrestricted = Input {
                played: &BTreeMap::new(),
                ..inp
            };
            if let Some(s) = &mut stop
                && !played.is_empty()
                && first_fit(&mut Search::new(&unrestricted), &[], &mut passes).is_ok()
            {
                let names: Vec<&str> = played.keys().map(String::as_str).collect();
                s.message = format!(
                    "The game doesn't fit with only the opponent's {} prints you picked: go Back and pick more of them.",
                    names.join(" and ")
                );
            }
            return result(&furthest, input, Vec::new(), Vec::new(), stop);
        }
    };
    let picks: Vec<usize> = run.points.iter().map(|p| p.picked).collect();
    let mut questions = Vec::new();
    // Per opponent's name with print choices: its questions' keys, and every print that fits
    // some copy.
    let mut by_name: Vec<(String, Vec<ChoiceKey>, BTreeSet<Print>)> = Vec::new();
    for (i, point) in run.points.iter().enumerate() {
        let print_of = |j: usize| match &point.options[j] {
            Pick::Print(p) => Some(p.clone()),
            Pick::Instance(_) => None,
        };
        let name = point.opponent_print.as_ref().filter(|n| !played.contains_key(*n));
        let mut fits = vec![point.picked];
        // A quiet choice is never asked: the first fit stands.
        if !point.forced && !point.quiet {
            for j in 0..point.options.len() {
                if j == point.picked {
                    continue;
                }
                let mut prefix = picks[..i].to_vec();
                prefix.push(j);
                if may_fit(first_fit(&mut search, &prefix, &mut passes)) {
                    fits.push(j);
                }
            }
        }
        if let Some(name) = name {
            let at = match by_name.iter().position(|(n, _, _)| n == name) {
                Some(at) => at,
                None => {
                    by_name.push((name.clone(), Vec::new(), BTreeSet::new()));
                    by_name.len() - 1
                }
            };
            by_name[at].2.extend(fits.iter().filter_map(|&j| print_of(j)));
            if fits.len() > 1 {
                by_name[at].1.push(point.key.clone());
            }
        }
        if fits.len() > 1 {
            fits.sort();
            let text = log_text
                .lines()
                .nth(point.key.line - 1)
                .unwrap_or_default()
                .trim()
                .to_string();
            questions.push(Question {
                key: point.key.clone(),
                text,
                node: point.node,
                prompt: point.prompt.clone(),
                options: fits.iter().map(|&j| point.options[j].clone()).collect(),
                current: point.options[point.picked].clone(),
            });
        }
    }
    let prints = by_name
        .into_iter()
        .filter(|(_, covers, _)| covers.len() >= 2)
        .map(|(name, covers, fit)| prints_question(&inp, &run, &answers, name, covers, fit, &mut passes))
        .collect();
    result(&run, input, questions, prints, unreadable)
}

/// The prints question for `name`, given the prints already known to fit (`fit`). A print
/// can fit a copy only with an earlier copy picked differently than the first fit did, so
/// each print left is tried at each copy, with nothing else fixed.
fn prints_question(
    inp: &Input,
    run: &Run,
    answers: &BTreeMap<ChoiceKey, Pick>,
    name: String,
    covers: Vec<ChoiceKey>,
    mut fit: BTreeSet<Print>,
    passes: &mut usize,
) -> PrintsQuestion {
    let keys: Vec<&ChoiceKey> = run
        .points
        .iter()
        .filter(|p| p.opponent_print.as_deref() == Some(name.as_str()))
        .map(|p| &p.key)
        .collect();
    for card in inp.cards.named(&name) {
        if fit.contains(&card.id) {
            continue;
        }
        let pick = Pick::Print(card.id.clone());
        let mut fits_at = |key: &ChoiceKey| {
            let mut forced = answers.clone();
            forced.insert(key.clone(), pick.clone());
            let with = Input {
                answers: &forced,
                ..*inp
            };
            match first_fit(&mut Search::new(&with), &[], passes) {
                Ok(run) => run
                    .points
                    .iter()
                    .any(|p| &p.key == key && p.forced && p.options[p.picked] == pick),
                // Not ruled out: keep the print (never drop one that might be the real game).
                Err(unfit) => unfit.gave_up,
            }
        };
        if keys.iter().any(|key| fits_at(key)) {
            fit.insert(card.id.clone());
        }
    }
    let options = inp
        .cards
        .named(&name)
        .into_iter()
        .filter(|c| fit.contains(&c.id))
        .map(|c| c.id.clone())
        .collect();
    PrintsQuestion {
        prompt: format!("Which {name} prints did the opponent play?"),
        name,
        options,
        covers,
    }
}

/// The prizes the log shows you taking, from a pass with none filled in (which prizes you
/// took doesn't depend on the others).
fn taken_prizes(
    read: &log::Log,
    cards: &Cards,
    input: &ImportInput,
    answers: &BTreeMap<ChoiceKey, Pick>,
    played: &BTreeMap<String, Vec<Print>>,
    passes: &mut usize,
) -> Vec<Print> {
    let inp = Input {
        log: read,
        cards,
        decklist: &input.decklist,
        prizes: &[],
        filled_from: 0,
        answers,
        played,
    };
    match first_fit(&mut Search::new(&inp), &[], passes) {
        Ok(run) => run.taken,
        Err(unfit) => unfit.furthest.taken,
    }
}

/// Your six prizes for the build pass, and where the filled-in ones start: the ones you took,
/// the ones you filled in, then unknown (last, since an unknown card leaving the deck makes
/// the rest of the deck unknown). `None` if that's more than six. A taken prize whose name
/// has prints with different text in your list stays unknown: the log names the card, not
/// the print, so the build pass asks which it was.
fn all_prizes(
    cards: &Cards,
    decklist: &Contents,
    taken: &[Print],
    filled: &[Print],
) -> Option<(Vec<Option<Print>>, usize)> {
    if taken.len() + filled.len() > 6 {
        return None;
    }
    let certain = |print: &Print| {
        let Some(card) = cards.of_print(print) else {
            return true;
        };
        decklist
            .iter()
            .filter_map(|(p, _)| cards.of_print(p))
            .filter(|c| c.name == card.name)
            .all(|c| c.id == card.id)
    };
    let mut prizes: Vec<Option<Print>> = taken.iter().filter(|p| certain(p)).cloned().map(Some).collect();
    let filled_from = prizes.len();
    prizes.extend(filled.iter().cloned().map(Some));
    prizes.resize(6, None);
    Some((prizes, filled_from))
}

/// Your prizes, asked last (`docs/live-import.md`, The prize question).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PrizeQuestion {
    /// The prizes the log shows you taking, in order.
    pub taken: Vec<Print>,
    /// What a prize not yet known could be, given the ones filled in: each card with how
    /// many more copies of it the whole game allows among the unknown prizes. Empty when all
    /// six are known.
    pub options: Vec<(Print, u32)>,
}

/// The prize question for `input` (its answers are kept; its prizes are the ones filled in).
/// A card is an option only if the whole game still fits with it among your prizes.
pub fn prize_question(log_text: &str, cards: &Cards, input: &ImportInput) -> PrizeQuestion {
    let Ok(read) = log::read(log_text) else {
        return PrizeQuestion {
            taken: Vec::new(),
            options: Vec::new(),
        };
    };
    let answers = answers_of(input);
    let played = played_of(input);
    let mut passes = 0;
    let taken = taken_prizes(&read, cards, input, &answers, &played, &mut passes);
    // Where the game stops with no extra prize filled in (a stop that has nothing to do with
    // prizes, like an unreadable line, doesn't rule a card out).
    let stop_line = |filled: &[Print], passes: &mut usize| -> Option<Option<usize>> {
        let (prizes, filled_from) = all_prizes(cards, &input.decklist, &taken, filled)?;
        let inp = Input {
            log: &read,
            cards,
            decklist: &input.decklist,
            prizes: &prizes,
            filled_from,
            answers: &answers,
            played: &played,
        };
        Some(match first_fit(&mut Search::new(&inp), &[], passes) {
            Ok(_) => None,
            // Not ruled out: count it as fitting, so the card stays an option.
            Err(unfit) if unfit.gave_up => None,
            Err(unfit) => unfit.furthest.failed.map(|f| f.line),
        })
    };
    let Some(baseline) = stop_line(&input.prizes, &mut passes) else {
        return PrizeQuestion {
            taken,
            options: Vec::new(),
        };
    };
    let unknown = 6usize.saturating_sub(taken.len() + input.prizes.len());
    let mut options = Vec::new();
    for (print, _) in &input.decklist {
        let mut filled = input.prizes.clone();
        let mut copies = 0;
        while (copies as usize) < unknown {
            filled.push(print.clone());
            if stop_line(&filled, &mut passes) != Some(baseline) {
                break;
            }
            copies += 1;
        }
        if copies > 0 {
            options.push((print.clone(), copies));
        }
    }
    PrizeQuestion { taken, options }
}

/// The first line of picks (extending `prefix`, in order) that fits the whole log, or the
/// pass that got furthest. `search` holds the passes so far over the same input, so a pass
/// only reads the log from where its picks differ from the last one.
fn first_fit(search: &mut Search, prefix: &[usize], passes: &mut usize) -> Result<Run, Unfit> {
    let mut decisions = prefix.to_vec();
    let mut furthest: Option<Run> = None;
    let mut backtrack = Backtrack;
    loop {
        search.pass(&decisions);
        *passes += 1;
        let Some(stop) = search.failed() else {
            return Ok(search.run());
        };
        let hard = stop.hard;
        let blame = match search.blame() {
            Some(name) => Blame::Names(BTreeSet::from([name.to_string()])),
            None => Blame::All,
        };
        let from = prefix.len().max(search.local_from().unwrap_or(0));
        let next = if hard {
            None
        } else {
            backtrack.next(search.points(), from, blame)
        };
        if furthest
            .as_ref()
            .is_none_or(|f| search.actions() > f.actions.len())
        {
            furthest = Some(search.run());
        }
        match next {
            Some(d) if *passes < MAX_PASSES => decisions = d,
            _ => {
                let unfit = Unfit {
                    furthest: Box::new(furthest.expect("set above")),
                    gave_up: next.is_some(),
                };
                return Err(unfit);
            }
        }
    }
}

/// Which choices a contradiction can be blamed on: any of them, or only those about these
/// card names (`Point::names`; a 4-copy contradiction blames its name).
#[derive(Clone, Debug, PartialEq)]
enum Blame {
    All,
    Names(BTreeSet<String>),
}

impl Blame {
    fn covers(&self, point: &Point) -> bool {
        match self {
            Blame::All => true,
            Blame::Names(names) => !names.is_disjoint(&point.names),
        }
    }
}

/// The search's backtracking, from one failed pass to the next decisions. Only the last
/// failure's blame counts, which leaves a hole (M5 08, closed as not
/// planned; its text is in git history, `aef5e9b`): once every option of a choice has failed, an earlier failure under it may have
/// hung on a choice the last one skips.
struct Backtrack;

impl Backtrack {
    /// After a pass with these choice points failed with `blame`: the decisions for the next
    /// pass (the picks up to a choice, then that choice's next option), or `None` if no
    /// choice past the first `prefix` can help. A choice the blame doesn't cover is skipped (a
    /// 4-copy contradiction often comes long after the pick that caused it).
    fn next(&mut self, points: &[Point], prefix: usize, blame: Blame) -> Option<Vec<usize>> {
        let j = (prefix..points.len()).rev().find(|&j| {
            let p = &points[j];
            !p.forced && p.picked + 1 < p.options.len() && blame.covers(p)
        })?;
        let mut d: Vec<usize> = points[..j].iter().map(|p| p.picked).collect();
        d.push(points[j].picked + 1);
        Some(d)
    }
}

/// Why no line of picks fit.
struct Unfit {
    /// The pass that got furthest.
    furthest: Box<Run>,
    /// The search ran out of passes (`MAX_PASSES`): some picks were never tried, so this
    /// doesn't show that nothing fits.
    gave_up: bool,
}

/// Whether an option stays in a question: it fits, or the search ran out of passes before it
/// could rule it out (never drop an option that might be the real game).
fn may_fit(fit: Result<Run, Unfit>) -> bool {
    match fit {
        Ok(_) => true,
        Err(u) => u.gave_up,
    }
}

fn result(
    run: &Run,
    input: &ImportInput,
    questions: Vec<Question>,
    prints: Vec<PrintsQuestion>,
    stop: Option<Stop>,
) -> ImportResult {
    let record = Record {
        format: FORMAT.to_string(),
        version: VERSION,
        viewpoint: Viewer::Player(log::YOU),
        source: Source::PtcglImport,
        players: [
            PlayerInfo {
                decklist: Some(input.decklist.clone()),
            },
            PlayerInfo::default(),
        ],
        start: start_of(&run.start),
        nodes: run
            .actions
            .iter()
            .map(|a| Node {
                parent: None,
                label: None,
                called: false,
                action: Arc::new(a.clone()),
            })
            .collect(),
    };
    let unknown_cards = run
        .used
        .iter()
        .filter(|n| !table::KNOWN.contains(&n.as_str()))
        .cloned()
        .collect();
    ImportResult {
        record,
        questions,
        prints,
        stop,
        unknown_cards,
    }
}

fn start_of(players: &[crate::game::record::StartPlayer; 2]) -> Start {
    Start {
        players: players.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_fixture(path: &str) -> String {
        let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    /// alakazam-mirror: the opponent's mulligan Alakazam defaults to TWM-82, and line 250
    /// (four more Alakazam using MEG-56's Psychic Draw) makes that a fifth. Only going back
    /// to the mulligan pick fits the log.
    fn mirror() -> (log::Log, Cards, Contents) {
        let log = log::read(&read_fixture("tests/fixtures/live/alakazam-mirror.txt")).unwrap();
        let cards = Cards::from_json(&read_fixture("../web/public/data/cards.json")).unwrap();
        let decklist = read_fixture("tests/fixtures/live/alakazam-mirror.deck.txt")
            .lines()
            .filter_map(|l| {
                let mut words: Vec<&str> = l.split_whitespace().collect();
                let count: u32 = words.first()?.parse().ok()?;
                let number = words.pop()?;
                let set = words.pop()?;
                Some((format!("{set}-{number}"), count))
            })
            .collect();
        (log, cards, decklist)
    }

    /// A made-up choice point about `name`, with two options, the given one picked.
    fn point(name: &str, picked: usize) -> Point {
        Point {
            key: ChoiceKey { line: 1, slot: 0 },
            node: 0,
            prompt: String::new(),
            options: vec![Pick::Instance(1), Pick::Instance(2)],
            picked,
            forced: false,
            opponent_print: None,
            quiet: false,
            names: BTreeSet::from([name.to_string()]),
        }
    }

    fn about(name: &str) -> Blame {
        Blame::Names(BTreeSet::from([name.to_string()]))
    }

    #[test]
    fn a_contradiction_tries_the_last_choice_with_an_untried_option() {
        let points = [point("Abra", 0), point("Dunsparce", 0), point("Alakazam", 1)];
        assert_eq!(Backtrack.next(&points, 0, Blame::All), Some(vec![0, 1]));
    }

    #[test]
    fn too_many_of_a_name_skips_choices_about_other_names() {
        let points = [point("Alakazam", 0), point("Dunsparce", 0), point("Alakazam", 1)];
        assert_eq!(Backtrack.next(&points, 0, about("Alakazam")), Some(vec![1]));
    }

    #[test]
    fn nothing_past_the_prefix_can_help() {
        let points = [point("Alakazam", 0), point("Dunsparce", 0)];
        assert_eq!(Backtrack.next(&points, 1, about("Alakazam")), None);
    }

    #[test]
    #[ignore = "hole 2 of M5 08 (git history, aef5e9b): fixing it alone stalls alakazam-mirror"]
    fn a_choice_out_of_options_answers_for_every_failure_under_it() {
        // The last Alakazam choice's first option failed for any reason (it could hang on
        // the Dunsparce choice), its second with too many Alakazam. Changing the Dunsparce
        // choice might let the first option fit, so it can't be skipped.
        let mut backtrack = Backtrack;
        let first = [point("Alakazam", 0), point("Dunsparce", 0), point("Alakazam", 0)];
        assert_eq!(backtrack.next(&first, 0, Blame::All), Some(vec![0, 0, 1]));
        let second = [point("Alakazam", 0), point("Dunsparce", 0), point("Alakazam", 1)];
        assert_eq!(backtrack.next(&second, 0, about("Alakazam")), Some(vec![0, 1]));
    }

    #[test]
    fn running_out_of_passes_says_so() {
        let (log, cards, decklist) = mirror();
        let (answers, played) = (BTreeMap::new(), BTreeMap::new());
        let inp = Input {
            log: &log,
            cards: &cards,
            decklist: &decklist,
            prizes: &[],
            filled_from: 0,
            answers: &answers,
            played: &played,
        };
        let mut passes = MAX_PASSES;
        let Err(unfit) = first_fit(&mut Search::new(&inp), &[], &mut passes) else {
            panic!("no passes left, yet it fit");
        };
        assert!(unfit.gave_up);
    }
}
