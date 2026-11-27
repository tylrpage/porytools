//! Inference pairs (`docs/live-import.md`, Tests): for every clue, a tiny hand-written Live
//! log in two versions. In one the clue settles the choice (no question); in its twin the
//! clue is missing or blocked, so the question is still asked.

use porytools_solver::game;
use porytools_solver::import::{self, ImportInput, ImportResult, Pick};

mod common;
use common::{asked_at, cards};

/// A game You go first in: the opening hands, the setup lines, then the turns.
fn game_log(hand: &[&str; 7], setup: &str, turns: &str) -> String {
    format!(
        "Setup
Player chose heads for the opening coin flip.
Player won the coin toss.
Player decided to go first.
Player drew 7 cards for the opening hand.
- 7 drawn cards.
   • {}
Opponent drew 7 cards for the opening hand.
- 7 drawn cards.
{}

{}",
        hand.join(", "),
        setup.trim(),
        turns.trim()
    )
}

/// The opponent's turn when they do nothing.
const PASS: &str = "Opponent's Turn
Opponent drew a card.
Opponent ended their turn.";

/// A decklist: these prints, and Basic Fighting Energy for the rest of the 60.
fn deck(cards: &[(&str, u32)]) -> ImportInput {
    let mut decklist: Vec<(String, u32)> = cards.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let used: u32 = cards.iter().map(|(_, n)| n).sum();
    decklist.push(("MEE-14".into(), 60 - used));
    ImportInput {
        decklist,
        ..Default::default()
    }
}

fn run(log: &str, input: &ImportInput) -> ImportResult {
    let r = import::import(log, &cards(), input);
    assert_eq!(r.stop, None, "{log}");
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    r
}

/// The clue settles the question on `line`: nothing is asked there.
fn settled(log: &str, input: &ImportInput, line: &str) {
    let r = run(log, input);
    let asked = asked_at(&r, log, line);
    assert!(asked.is_empty(), "{line:?} was asked: {asked:?}");
}

/// The question on `line` is asked, with `options` options.
fn asked(log: &str, input: &ImportInput, line: &str, options: usize) -> Vec<Pick> {
    let r = run(log, input);
    let asked = asked_at(&r, log, line);
    assert_eq!(asked.len(), 1, "{line:?}: {:?}", r.questions);
    assert_eq!(asked[0].options.len(), options, "{:?}", asked[0]);
    asked[0].options.clone()
}

const WALL: &str = "Opponent played Walking Wake to the Active Spot.";

// ---- attack cost ------------------------------------------------------------------------

/// Two Riolu on the Bench, one with an Energy; Switch brings one in, and it attacks.
fn cost_log(both_can_pay: bool) -> String {
    let attach = if both_can_pay {
        "Player attached Basic Fighting Energy to Riolu in the Active Spot.\n"
    } else {
        ""
    };
    game_log(
        &[
            "Solrock",
            "Riolu",
            "Riolu",
            "Switch",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        &format!(
            "Player played Solrock to the Active Spot.
Player played Riolu to the Bench.
Player played Riolu to the Bench.
{WALL}"
        ),
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
Player attached Basic Fighting Energy to Riolu on the Bench.
Player ended their turn.

{PASS}

Player's Turn
Player drew Basic Fighting Energy.
Player played Switch.
- Player's Riolu was switched with Player's Solrock to become the Active Pokémon.
Player's Riolu is now in the Active Spot.
{attach}Player's Riolu used Accelerating Stab on Opponent's Walking Wake for 30 damage.
Player ended their turn."
        ),
    )
}

#[test]
fn attack_cost_settles_which_pokemon_was_switched_in() {
    let input = deck(&[("MEG-75", 1), ("MEG-76", 2), ("MEG-130", 1)]);
    settled(&cost_log(false), &input, "Player played Switch.");
    asked(&cost_log(true), &input, "Player played Switch.", 2);
}

// ---- Retreat Cost -----------------------------------------------------------------------

/// One Riolu of each print (Retreat Cost 1 and 2): the one you started with retreats.
fn retreat_log(balloon: bool) -> String {
    let (attach, discard) = if balloon {
        ("Player attached Air Balloon to Riolu in the Active Spot.", "")
    } else {
        (
            "Player attached Basic Fighting Energy to Riolu in the Active Spot.",
            "\n- Basic Fighting Energy was discarded from Player's Riolu.",
        )
    };
    game_log(
        &[
            "Riolu",
            "Solrock",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Air Balloon",
            "Basic Fighting Energy",
        ],
        &format!(
            "Player played Riolu to the Active Spot.
Player played Solrock to the Bench.
{WALL}"
        ),
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
{attach}
Player retreated Riolu to the Bench.{discard}
Player's Solrock is now in the Active Spot.
Player ended their turn."
        ),
    )
}

#[test]
fn retreat_cost_settles_the_print() {
    let input = deck(&[("PRE-50", 1), ("MEG-76", 1), ("MEG-75", 1), ("ASC-181", 1)]);
    let opening = "Player drew 7 cards for the opening hand.";
    settled(&retreat_log(false), &input, opening);
    // Air Balloon changes the Retreat Cost: the discards prove nothing.
    asked(&retreat_log(true), &input, opening, 2);
}

// ---- legal targets ----------------------------------------------------------------------

/// A Riolu with an Energy from turn 1, and one played on turn 1 (`early`) or the turn it
/// evolves.
fn evolve_log(early: bool) -> String {
    let bench = "Player played Riolu to the Bench.\n";
    let (t1, t3) = if early { (bench, "") } else { ("", bench) };
    game_log(
        &[
            "Solrock",
            "Riolu",
            "Riolu",
            "Mega Lucario ex",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        &format!(
            "Player played Solrock to the Active Spot.
Player played Riolu to the Bench.
{WALL}"
        ),
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
Player attached Basic Fighting Energy to Riolu on the Bench.
{t1}Player ended their turn.

{PASS}

Player's Turn
Player drew Basic Fighting Energy.
{t3}Player evolved Riolu to Mega Lucario ex on the Bench.
Player ended their turn."
        ),
    )
}

#[test]
fn a_pokemon_played_this_turn_cant_evolve() {
    let input = deck(&[("MEG-75", 1), ("MEG-76", 2), ("MEG-77", 1)]);
    let line = "Player evolved Riolu to Mega Lucario ex on the Bench.";
    settled(&evolve_log(false), &input, line);
    asked(&evolve_log(true), &input, line, 2);
}

/// Two Riolu on the Bench; one gets a Tool (or an Energy), then the other an Air Balloon.
fn tool_log(first_tool: bool) -> String {
    let first = if first_tool {
        "Air Balloon"
    } else {
        "Basic Fighting Energy"
    };
    game_log(
        &[
            "Solrock",
            "Riolu",
            "Riolu",
            "Air Balloon",
            "Air Balloon",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        &format!(
            "Player played Solrock to the Active Spot.
Player played Riolu to the Bench.
Player played Riolu to the Bench.
{WALL}"
        ),
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
Player attached {first} to Riolu on the Bench.
Player ended their turn.

{PASS}

Player's Turn
Player drew Basic Fighting Energy.
Player attached Air Balloon to Riolu on the Bench.
Player ended their turn."
        ),
    )
}

#[test]
fn a_pokemon_holds_one_tool() {
    let input = deck(&[("MEG-75", 1), ("MEG-76", 2), ("ASC-181", 2)]);
    let line = "Player attached Air Balloon to Riolu on the Bench.";
    // The question would be on the second Air Balloon: the first is on two equal Riolu.
    let log = tool_log(true);
    let r = run(&log, &input);
    assert!(r.questions.is_empty(), "{:?}", r.questions);
    let log = tool_log(false);
    let r = run(&log, &input);
    let asked: Vec<_> = r
        .questions
        .iter()
        .filter(|q| q.key.line == common::line_of(&log, line, 0))
        .collect();
    assert_eq!(asked.len(), 1, "{:?}", r.questions);
    assert_eq!(asked[0].options.len(), 2);
}

// ---- Weakness, Resistance and damage type -----------------------------------------------

/// Your Riolu attacks the opponent's Active `target`; `after` is the rest of the attack line.
fn hit_log(target: &str, after: Option<&str>) -> String {
    let attack = match after {
        Some(after) => format!("Player's Riolu used Accelerating Stab on Opponent's {target} for {after}\n"),
        None => String::new(),
    };
    game_log(
        &[
            "Riolu",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        &format!(
            "Player played Riolu to the Active Spot.
Opponent played {target} to the Active Spot."
        ),
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
Player attached Basic Fighting Energy to Riolu in the Active Spot.
Player ended their turn.

{PASS}

Player's Turn
Player drew Basic Fighting Energy.
{attack}Player ended their turn."
        ),
    )
}

fn riolu_deck() -> ImportInput {
    deck(&[("MEG-76", 1)])
}

#[test]
fn weakness_settles_the_print() {
    // Zapdos: 30C-55 is weak to Fighting; PR-SV-157 and TWM-65 resist it.
    let line = "Opponent played Zapdos to the Active Spot.";
    let weak = hit_log(
        "Zapdos",
        Some("60 damage. Opponent's Zapdos took 30 more damage because of Fighting Weakness."),
    );
    settled(&weak, &riolu_deck(), line);
    let resists = hit_log(
        "Zapdos",
        Some("0 damage. Opponent's Zapdos took 30 less damage because of Fighting Resistance."),
    );
    let options = asked(&resists, &riolu_deck(), line, 2);
    assert!(!options.contains(&Pick::Print("30C-55".into())));
    asked(&hit_log("Zapdos", None), &riolu_deck(), line, 3);
}

#[test]
fn resistance_and_its_absence_settle_the_print() {
    // Phantump: CRI-38 resists Fighting; TWM-12 doesn't, so with no Resistance line it was
    // TWM-12 (the attacker's type shows Resistance would have applied).
    let line = "Opponent played Phantump to the Active Spot.";
    let resists = hit_log(
        "Phantump",
        Some("0 damage. Opponent's Phantump took 30 less damage because of Fighting Resistance."),
    );
    settled(&resists, &riolu_deck(), line);
    settled(&hit_log("Phantump", Some("30 damage.")), &riolu_deck(), line);
    asked(&hit_log("Phantump", None), &riolu_deck(), line, 2);
}

// ---- attack names -----------------------------------------------------------------------

/// The opponent's Charcadet (five prints, different attacks) attacks, or doesn't.
fn charcadet_log(attacks: bool) -> String {
    let attack = if attacks {
        "Opponent attached Basic Fire Energy to Charcadet in the Active Spot.
Opponent's Charcadet used Will-O-Wisp on Player's Riolu for 20 damage."
    } else {
        "Opponent ended their turn."
    };
    game_log(
        &[
            "Riolu",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        "Player played Riolu to the Active Spot.
Opponent played Charcadet to the Active Spot.",
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
Player ended their turn.

Opponent's Turn
Opponent drew a card.
{attack}"
        ),
    )
}

#[test]
fn an_attack_name_settles_the_print() {
    let line = "Opponent played Charcadet to the Active Spot.";
    settled(&charcadet_log(true), &riolu_deck(), line);
    asked(&charcadet_log(false), &riolu_deck(), line, 5);
}

// ---- Knock Outs -------------------------------------------------------------------------

/// The opponent's Sandy Shocks Knocks Out your Active Riolu; another Riolu is on the Bench.
/// If `stadium`, Gravity Mountain is in play (it changes HP, so damage proves nothing).
fn ko_log(stadium: bool) -> String {
    let played = if stadium {
        "Player played Gravity Mountain to the Stadium spot.\n"
    } else {
        ""
    };
    game_log(
        &[
            "Riolu",
            "Riolu",
            "Gravity Mountain",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        "Player played Riolu to the Active Spot.
Player played Riolu to the Bench.
Opponent played Sandy Shocks to the Active Spot.",
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
{played}Player ended their turn.

Opponent's Turn
Opponent drew a card.
Opponent attached Basic Fighting Energy to Sandy Shocks in the Active Spot.
Opponent's Sandy Shocks used Magnetic Burst on Player's Riolu for 80 damage.

Player's Riolu was Knocked Out!
Opponent took a Prize card.
A card was added to Opponent's hand.
Player's Riolu is now in the Active Spot."
        ),
    )
}

#[test]
fn only_a_pokemon_with_enough_damage_is_knocked_out() {
    let input = deck(&[("MEG-76", 2), ("SSP-177", 1)]);
    let line = "Player's Riolu was Knocked Out!";
    settled(&ko_log(false), &input, line);
    asked(&ko_log(true), &input, line, 2);
}

/// Riolu with an Energy and a bare one on the Bench; Switch brings one in. If `ko`, it's
/// Knocked Out later and the discards show which (a later line settles an earlier choice).
fn discard_log(ko: bool) -> String {
    let end = if ko {
        "Opponent attached Basic Fighting Energy to Sandy Shocks in the Active Spot.
Opponent's Sandy Shocks used Magnetic Burst on Player's Riolu for 80 damage.

Player's Riolu was Knocked Out!
Basic Fighting Energy was discarded from Player's Riolu.
Opponent took a Prize card.
A card was added to Opponent's hand.
Player's Solrock is now in the Active Spot."
    } else {
        "Opponent ended their turn."
    };
    game_log(
        &[
            "Solrock",
            "Riolu",
            "Riolu",
            "Switch",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
            "Basic Fighting Energy",
        ],
        "Player played Solrock to the Active Spot.
Player played Riolu to the Bench.
Player played Riolu to the Bench.
Opponent played Sandy Shocks to the Active Spot.",
        &format!(
            "Player's Turn
Player drew Basic Fighting Energy.
Player attached Basic Fighting Energy to Riolu on the Bench.
Player played Switch.
- Player's Riolu was switched with Player's Solrock to become the Active Pokémon.
Player's Riolu is now in the Active Spot.
Player ended their turn.

Opponent's Turn
Opponent drew a card.
{end}"
        ),
    )
}

#[test]
fn a_later_knock_out_settles_an_earlier_choice() {
    let input = deck(&[("MEG-75", 1), ("MEG-76", 2), ("MEG-130", 1)]);
    let line = "Player played Switch.";
    settled(&discard_log(true), &input, line);
    asked(&discard_log(false), &input, line, 2);
}

// ---- your decklist's counts -------------------------------------------------------------

#[test]
fn your_list_limits_the_prints() {
    // Two Riolu in the opening hand, one of each print in the list: the hand is the same
    // whichever copy is called which, so nothing is asked there. What matters is which one
    // you put in the Active Spot.
    let log = hit_log("Walking Wake", None).replacen(
        "Riolu, Basic Fighting Energy, Basic Fighting Energy",
        "Riolu, Riolu, Basic Fighting Energy",
        1,
    );
    let opening = "Player drew 7 cards for the opening hand.";
    let start = "Player played Riolu to the Active Spot.";
    let r = run(&log, &deck(&[("PRE-50", 1), ("MEG-76", 1)]));
    assert!(asked_at(&r, &log, opening).is_empty(), "{:?}", r.questions);
    assert_eq!(asked_at(&r, &log, start).len(), 1, "{:?}", r.questions);
    // Two of each: the hand could be two PRE-50, one of each, or two MEG-76.
    let r = run(&log, &deck(&[("PRE-50", 2), ("MEG-76", 2)]));
    let opening_qs = asked_at(&r, &log, opening);
    assert_eq!(opening_qs.len(), 2, "{:?}", r.questions);
    assert_eq!(opening_qs[0].options.len(), 2);
}
