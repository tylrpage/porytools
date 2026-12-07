//! Imports put cards on the deck's top or bottom where the game did (ticket M5 06): Recon
//! Directive's other card and Ruler's Roar's rest on the bottom, Ciphermaniac's Codebreaking's
//! two cards on top, until the next shuffle. Special Red Card's hand still goes to the pool.
//! Each log is cut just after the card's entry and the deck read at the end of what's left.

use porytools_solver::game::{self, Record, State};
use porytools_solver::import::{self, ImportInput};

mod common;
use common::{cards, decklist, line_of, read};

const OPPONENT: usize = 1;

/// The log up to and including the entry on 1-based `line` (with its sub-entries and lists).
fn cut_after(log: &str, line: usize) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let mut end = line;
    while end < lines.len() && (lines[end].starts_with('-') || lines[end].starts_with(' ')) {
        end += 1;
    }
    lines[..end].join("\n") + "\n"
}

fn import_log(name: &str, log: &str) -> Record {
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(log, &cards(), &input);
    assert_eq!(r.stop, None, "{name}");
    assert!(
        game::check(&r.record).is_empty(),
        "{name}: {:?}",
        game::check(&r.record)
    );
    r.record
}

fn end_state(record: &Record) -> State {
    game::fold(record, record.main_line_end()).unwrap()
}

/// The state just after the `n`-th (0-based) entry reading `text` in fixture `name`.
fn after(name: &str, text: &str, n: usize) -> State {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    end_state(&import_log(name, &cut_after(&log, line_of(&log, text, n))))
}

/// The state just before that entry.
fn before(name: &str, text: &str, n: usize) -> State {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    end_state(&import_log(name, &cut_after(&log, line_of(&log, text, n) - 1)))
}

const RECON: &str = "Opponent's Drakloak used Recon Directive.";

#[test]
fn recon_directive_puts_the_other_card_on_the_bottom() {
    let (b, a) = (
        before("alakazam-dragapult", RECON, 0),
        after("alakazam-dragapult", RECON, 0),
    );
    let (db, da) = (&b.players[OPPONENT].deck, &a.players[OPPONENT].deck);
    assert!(db.bottom.is_empty());
    assert_eq!(da.bottom.len(), 1);
    // One card went to the hand; the other stayed in the deck.
    assert_eq!(da.size(), db.size() - 1);
    assert_eq!(da.count, db.count - 2);
}

#[test]
fn a_second_recon_directive_puts_its_card_under_the_first() {
    // The next turn's draw takes from the pool, so the first bottom card stays.
    let first = after("alakazam-dragapult", RECON, 0).players[OPPONENT]
        .deck
        .bottom
        .clone();
    let second = after("alakazam-dragapult", RECON, 1).players[OPPONENT]
        .deck
        .bottom
        .clone();
    assert_eq!(second.len(), 2);
    assert_eq!(second[0], first[0]);
}

#[test]
fn a_later_shuffle_returns_recon_directives_card_to_the_pool() {
    // Unfair Stamp: "- Opponent shuffled 5 cards into their deck."
    let s = after("alakazam-dragapult", "Opponent played Unfair Stamp.", 0);
    assert!(s.players[OPPONENT].deck.bottom.is_empty());
}

const ROAR: &str = "Opponent's Mega Rayquaza ex used Ruler's Roar.";

#[test]
fn rulers_roar_puts_the_rest_of_the_four_on_the_bottom() {
    // One Basic Energy attached: the other 3 go to the bottom.
    let (b, a) = (
        before("alakazam-mrayquaza-2", ROAR, 0),
        after("alakazam-mrayquaza-2", ROAR, 0),
    );
    assert_eq!(a.players[OPPONENT].deck.bottom.len(), 3);
    assert_eq!(
        a.players[OPPONENT].deck.size(),
        b.players[OPPONENT].deck.size() - 1
    );
    let a = after("alakazam-mrayquaza-3", ROAR, 1);
    assert_eq!(a.players[OPPONENT].deck.bottom.len(), 3);
}

#[test]
fn rulers_roar_with_no_basic_energy_found_puts_all_four_on_the_bottom() {
    let (b, a) = (
        before("alakazam-mrayquaza-3", ROAR, 0),
        after("alakazam-mrayquaza-3", ROAR, 0),
    );
    assert_eq!(a.players[OPPONENT].deck.bottom.len(), 4);
    assert_eq!(a.players[OPPONENT].deck.size(), b.players[OPPONENT].deck.size());
    // Crispin's search shuffles them back.
    let s = after("alakazam-mrayquaza-3", "Opponent played Crispin.", 0);
    assert!(s.players[OPPONENT].deck.bottom.is_empty());
}

const CIPHER: &str = "Opponent played Ciphermaniac's Codebreaking.";

#[test]
fn ciphermaniacs_codebreaking_puts_two_cards_on_top() {
    let (b, a) = (
        before("alakazam-mrayquaza", CIPHER, 0),
        after("alakazam-mrayquaza", CIPHER, 0),
    );
    assert_eq!(a.players[OPPONENT].deck.top.len(), 2);
    assert_eq!(a.players[OPPONENT].deck.size(), b.players[OPPONENT].deck.size());
    // Delta Gift's search shuffles them back.
    let s = after(
        "alakazam-mrayquaza",
        "Opponent's Mega Kangaskhan ex used Delta Gift.",
        0,
    );
    assert!(s.players[OPPONENT].deck.top.is_empty());
}

#[test]
fn ciphermaniacs_two_cards_are_drawn_first() {
    // The real log shuffles them back before any draw, so it's cut after Ciphermaniac's
    // Codebreaking and continued by hand to the opponent's next draw.
    let name = "alakazam-mrayquaza";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let cut = cut_after(&log, line_of(&log, CIPHER, 0));
    let top = end_state(&import_log(name, &cut)).players[OPPONENT]
        .deck
        .top
        .clone();
    let more = cut
        + "Opponent ended their turn.\n\nPlayer's Turn\nPlayer drew Special Red Card.\n\
           Player ended their turn.\n\nOpponent's Turn\nOpponent drew a card.\n";
    let s = end_state(&import_log(name, &more));
    let deck = &s.players[OPPONENT].deck;
    assert_eq!(deck.top, top[1..]);
    assert_eq!(s.players[OPPONENT].hand.last(), Some(&top[0]));
}

#[test]
fn special_red_cards_hand_still_goes_to_the_pool() {
    let s = after("alakazam-hydrapple", "Player played Special Red Card.", 0);
    assert!(s.players[OPPONENT].deck.bottom.is_empty());
}

#[test]
fn a_whole_deck_search_finding_the_card_recon_directive_put_on_the_bottom_folds() {
    // Made up: a 17-card deck whose pool Recon Directive empties, leaving 1 card on the
    // bottom; Ultra Ball then finds the second Drakloak, which can only be that card.
    let name = "search-finds-bottom";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let recon = after(name, "Player's Drakloak used Recon Directive.", 0);
    let deck = &recon.players[0].deck;
    assert_eq!((deck.count, deck.bottom.len()), (0, 1));
    let s = end_state(&import_log(name, &log));
    let me = &s.players[0];
    assert!(me.deck.bottom.is_empty());
    assert_eq!(me.deck.count, 0);
    let drakloaks = me
        .hand
        .iter()
        .filter(|&&id| s.print_of(id) == Some("TWM-129"))
        .count();
    assert_eq!(drakloaks, 1);
}

#[test]
fn an_opponent_search_finding_the_card_recon_directive_put_on_the_bottom_folds() {
    // Made up: the opponent draws their deck down to 2 cards, Recon Directive takes one and
    // puts the other on the bottom, and Ultra Ball then finds the card on the bottom. The
    // log gives no look at the deck for the opponent's search, so their known cards rejoin
    // the pool before it takes its card.
    let name = "opponent-search-finds-bottom";
    let recon = after(name, RECON, 0);
    let deck = &recon.players[OPPONENT].deck;
    assert_eq!((deck.count, deck.bottom.len()), (0, 1));
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let s = end_state(&import_log(name, &log));
    let deck = &s.players[OPPONENT].deck;
    assert!(deck.bottom.is_empty());
    assert_eq!(deck.count, 0);
}
