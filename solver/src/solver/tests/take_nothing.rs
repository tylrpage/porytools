//! Taking nothing at a search (ticket M6b 26, `docs/solver.md`, "Searches sharing a deck" and
//! "Taking nothing"): a getting rule written once for every piece. At a search for a kind of
//! card, when nothing it can find is needed by the ways left or usable this turn, taking
//! nothing is one more option, valued like the others; on a tie it comes first. A search for
//! "any card" must take one while the deck has cards (owner, 2026-12-07). Each board is small,
//! the prizes known, and the rules' odds are checked against the reference search's.
//!
//! The cards, from their text: Poké Pad (POR-81) searches for a Pokémon that doesn't have a
//! Rule Box; Buddy-Buddy Poffin (TEF-144) for up to 2 Basic Pokémon with 70 HP or less, onto
//! the Bench; Lunatone's Lunar Cycle (MEG-74), with Solrock in play, discards a Basic Fighting
//! Energy to draw 3; Makuhita (MEG-72) is a Basic with 80 HP, Budew (PRE-4) one with 30 HP;
//! the test-only Card Search Item: "Search your deck for a card and put it into your hand."

use super::can_attack::best_line;
use super::in_play_loop::{DREEPY, board, in_play, pool};
use super::inert::{LUNATONE, SOLROCK, contents, play_first};
use super::line_rules::answer;
use super::*;
use crate::engine::Session;
use crate::solver::{GoalAnswer, LineStep, OptionPlay, Place};

const PSYCHIC: &str = "MEE-5";
const BUDEW: &str = "PRE-4";
const POFFIN: &str = "TEF-144";

/// Going second, after a Poké Pad that found nothing (the prizes 6 Psychic Energy): Lunatone
/// Active, Solrock on the Bench, a Basic Fighting Energy, a second Poké Pad and 2 Psychic Energy
/// in hand. The deck: Ultra Ball, Makuhita and `psychic` Psychic Energy, no Basic Fighting
/// Energy. The goal is "Ultra Ball in hand": the Pad finds only Makuhita, no card a way needs
/// and no out, so it is played to thin the deck before Lunar Cycle's draw (rule 5).
fn pad_before_lunar_cycle(psychic: u32) -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 2),
        (FIGHTING, 1),
        (ULTRA_BALL, 1),
        (MAKUHITA, 1),
        (PSYCHIC, 9 + psychic),
    ]);
    let hand = [LUNATONE, SOLROCK, POKE_PAD, FIGHTING, POKE_PAD, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[PSYCHIC; 6], PSYCHIC);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().players[0].deck.size(), 2 + psychic);
    s
}

/// The reference search's odds, checked equal to the rules'.
fn checked(s: &Session<'static>, goal: &Goal) -> (f64, GoalAnswer) {
    let record = s.record();
    let reference = odds_at(record, record.main_line_end(), goal);
    let answer = answer(s, goal);
    let GoalAnswer::Odds { odds, .. } = &answer else {
        panic!("already true");
    };
    assert!(
        close(*odds, reference),
        "{odds} by the rules vs the reference's {reference}"
    );
    (*odds, answer)
}

/// The first options step after the line's commands and choices.
fn options_after_the_pad(answer: &GoalAnswer) -> Vec<(OptionPlay, String, f64)> {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let LineStep::Command { next, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let LineStep::Options { options, .. } = &**next else {
        panic!("no options at the Pad's search: {next:?}");
    };
    options
        .iter()
        .map(|o| (o.play, o.print.clone(), o.odds))
        .collect()
}

#[test]
fn a_take_that_thins_the_deck_before_a_draw_wins_over_taking_nothing() {
    // 10 cards: the Pad takes Makuhita, then Lunar Cycle draws 3 of 9 for Ultra Ball: 1/3.
    // Taking nothing, it draws 3 of 10: 3/10.
    let s = pad_before_lunar_cycle(8);
    let (odds, answer) = checked(&s, &in_hand(ULTRA_BALL, 1));
    assert!(close(odds, 1.0 / 3.0), "{odds}");
    let options = options_after_the_pad(&answer);
    assert_eq!(options.len(), 2, "{options:?}");
    assert_eq!(
        (options[0].0, options[0].1.as_str()),
        (OptionPlay::Take, MAKUHITA)
    );
    assert!(close(options[0].2, 1.0 / 3.0), "{options:?}");
    assert_eq!(options[1].0, OptionPlay::TakeNothing);
    assert!(close(options[1].2, 3.0 / 10.0), "{options:?}");
}

#[test]
fn on_a_tie_the_line_takes_nothing() {
    // 3 cards: Lunar Cycle draws the whole deck whatever the Pad takes, so both reach Ultra
    // Ball for sure. Taking nothing ties and comes first; taking Makuhita stays listed.
    let s = pad_before_lunar_cycle(1);
    let (odds, answer) = checked(&s, &in_hand(ULTRA_BALL, 1));
    assert_eq!(odds, 1.0);
    let options = options_after_the_pad(&answer);
    assert_eq!(options.len(), 2, "{options:?}");
    assert_eq!(options[0].0, OptionPlay::TakeNothing, "{options:?}");
    assert_eq!(
        (options[1].0, options[1].1.as_str()),
        (OptionPlay::Take, MAKUHITA)
    );
    assert_eq!(options[1].2, 1.0, "{options:?}");
}

#[test]
fn buddy_buddy_poffin_benches_nothing_when_the_last_bench_spot_is_needed_later() {
    // "Makuhita in play" (80 HP: Poffin can't find it), four Dreepy on the Bench, Poffin and the
    // Draw 4 Supporter in hand. Poffin finds only Budew, no card a way needs and no out: played
    // before the Supporter and benching nothing, it leaves the hand, so the Supporter draws 4
    // for Makuhita from one card fewer (4/n), and the last Bench spot stays for Makuhita.
    // Benching Budew would take it (0%); kept, Poffin goes back into the deck (4/(n + 1)).
    let s = board(&[DREEPY; 4], &[POFFIN], &[(MAKUHITA, 1), (BUDEW, 2)]);
    let n = pool(&s, 2);
    let (odds, answer) = checked(&s, &in_play(MAKUHITA, Place::InPlay));
    assert!(close(odds, 4.0 / n as f64), "{odds} vs 4/{n}");
    let line = best_line(&s, &answer);
    assert_eq!(
        line[..3],
        ["Buddy-Buddy Poffin", "()", "Draw 4 Supporter"],
        "{line:?}"
    );
}

#[test]
fn a_search_for_any_card_never_takes_nothing() {
    // As the Poffin board with the test-only Card Search Item instead: it must take a card while
    // the deck has cards (owner, 2026-12-07), so it takes Makuhita, which is then benched.
    let s = board(&[DREEPY; 4], &[CARD_SEARCH_ITEM], &[(MAKUHITA, 1), (BUDEW, 2)]);
    let (odds, answer) = checked(&s, &in_play(MAKUHITA, Place::InPlay));
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line, ["Card Search Item", "(Makuhita)", "bench Makuhita"]);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        unreachable!()
    };
    assert!(!takes_nothing_anywhere(&tree.root), "{:?}", tree.root);
}

/// Whether any choice of the line, or any option, takes nothing.
fn takes_nothing_anywhere(step: &LineStep) -> bool {
    match step {
        LineStep::Command { next, .. } => takes_nothing_anywhere(next),
        LineStep::Choice { picks, next, .. } => picks.is_empty() || takes_nothing_anywhere(next),
        LineStep::Options { options, .. } => options
            .iter()
            .any(|o| o.play == OptionPlay::TakeNothing || takes_nothing_anywhere(&o.line)),
        LineStep::Chance { outcomes, .. } => outcomes
            .iter()
            .any(|b| b.next.as_deref().is_some_and(takes_nothing_anywhere)),
        LineStep::End { .. } => false,
    }
}
