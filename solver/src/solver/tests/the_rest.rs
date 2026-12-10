//! The rest at a draw (M6b 39, `docs/solver.md`, "One model", "Exactness", "Tracked and the
//! rest"): a card that is no card a way needs, no out not spent, no requirement card of one and
//! no card a line rule can play or read this turn is counted with the rest, as one number,
//! whatever its own effect and whatever the decklist. Expected values from the closed form
//! and the reference search.

use super::draw_before_shuffle::reference;
use super::line_rules::question;
use super::*;
use crate::engine::Command;
use crate::solver::{Attempt, DrawReport, GoalAnswer, reported_attempt};

/// "Shuffle up to 2 Pokémon from your discard pile into your deck." Moves cards, but no rule
/// plays it for a card in the hand.
pub(super) const RECYCLE: &str = RECYCLE_ITEM;
/// "Devolve 1 of your evolved Fighting Pokémon ...": moves cards, no rule plays it.
pub(super) const DEVOLVE: &str = DEVOLVE_ITEM;

/// Going second, Makuhita Active with a Psychic Energy attached after the test-only Item search
/// (whatever it takes, it ends in the hand), Lillie's Determination and Psychic Energy in the
/// hand, the 6 prizes Psychic Energy and known since the search. The deck: 2 Riolu, 4 of each
/// effect Item above, `extra` and Psychic Energy to 60. Lillie's is the only play: it shuffles
/// the hand in and draws 8 of 50 (60 less the prizes, Makuhita, the Item search, the Energy
/// attached and Lillie's).
pub(super) fn lillies_with_effect_cards(extra: &[(&'static str, u32)]) -> Session<'static> {
    let others: u32 = extra.iter().map(|(_, n)| n).sum();
    let mut list = vec![
        (MAKUHITA, 1),
        (LILLIES_DETERMINATION, 1),
        (RIOLU, 2),
        (RECYCLE, 4),
        (DEVOLVE, 4),
        (ITEM_SEARCH_ITEM, 1),
        (PSYCHIC, 47 - others),
    ];
    list.extend_from_slice(extra);
    let hand = [
        MAKUHITA,
        LILLIES_DETERMINATION,
        ITEM_SEARCH_ITEM,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let mut s = your_turn_1_going_second(super::inert::contents(&list), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
    super::inert::play_first(&mut s, ITEM_SEARCH_ITEM);
    let energy = crate::cards::testing::in_hand(&s, PSYCHIC)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card: energy, onto }).unwrap();
    s
}

/// The line rules' odds and Lillie's draw, as the report's solver section has it.
fn lillies_draw(s: &Session, goal: &Goal) -> (f64, DrawReport) {
    let record = s.record().clone();
    let Attempt::Answer {
        answer: GoalAnswer::Odds { odds, solver, .. },
        ..
    } = reported_attempt(&question(&record, goal), u64::MAX)
    else {
        panic!("no odds");
    };
    let [draw] = &solver.draws[..] else {
        panic!("one draw: {:?}", solver.draws);
    };
    assert_eq!(draw.card, "Lillie's Determination");
    (odds, draw.clone())
}

/// "Riolu in hand" from Lillie's draw of 8 of 50 with 2 Riolu: 1 − C(48, 8)/C(50, 8).
fn riolu_odds() -> f64 {
    1.0 - (42.0 * 41.0) / (50.0 * 49.0)
}

#[test]
fn effect_cards_no_rule_plays_count_with_the_rest() {
    // Recycle and Devolve move cards, but no rule plays them for "Riolu in hand", and nothing
    // reads them: they count with the Energy, and the draw has one group per Riolu count (0, 1
    // or 2: one is all the goal reads), not one per count of each Item too.
    let s = lillies_with_effect_cards(&[]);
    let goal = in_hand(RIOLU, 1);
    let (odds, draw) = lillies_draw(&s, &goal);
    assert!(close(odds, riolu_odds()), "{odds} vs {}", riolu_odds());
    for print in [RECYCLE, DEVOLVE, PSYCHIC] {
        assert!(
            draw.harmless.iter().any(|p| p == print),
            "{print}: {:?}",
            draw.harmless
        );
    }
    assert_eq!(draw.groups.len(), 2, "{:?}", draw.groups);
    let reference = reference(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}

#[test]
fn a_decklist_that_reads_the_hands_size_counts_the_rest_together_too() {
    // A Supporter that draws until the hand has 6 cards reads the hand's size, so the rules
    // before a shuffle are off for this decklist. The draw still counts the rest together: the
    // hands of a group have the same size. Once Lillie's is played the Supporter can't be, so it
    // is in the rest as well.
    let s = lillies_with_effect_cards(&[(HAND_SIZE_SUPPORTER, 2)]);
    let goal = in_hand(RIOLU, 1);
    let (odds, draw) = lillies_draw(&s, &goal);
    assert!(close(odds, riolu_odds()), "{odds} vs {}", riolu_odds());
    for print in [RECYCLE, DEVOLVE, PSYCHIC, HAND_SIZE_SUPPORTER] {
        assert!(
            draw.harmless.iter().any(|p| p == print),
            "{print}: {:?}",
            draw.harmless
        );
    }
    assert_eq!(draw.groups.len(), 2, "{:?}", draw.groups);
    let reference = reference(&s, &goal);
    assert!(close(odds, reference), "{odds} vs the reference's {reference}");
}
