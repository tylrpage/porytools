//! A requirement of a way has ways of its own (ticket M6b 54, #122, `docs/solver.md`, "Outs",
//! "A requirement of a way"): a name a way not spent requires in play while none is there is a
//! missing In play piece, met by a play from the hand (its Basic benched) or a search for it,
//! at every thinning level, while the Bench keeps room for the goal's own ways. A way whose
//! cost takes only cards the goal is missing never helps, so no play is made toward it.
//! Expected odds are closed forms from the card text, each never above the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76) and Makuhita (MEG-72) are Basics with no Ability;
//! Mega Lucario ex (MEG-77) evolves from Riolu; Hariyama (MEG-73) from Makuhita; Solrock
//! (MEG-75) a Basic used as blank; Lunatone (MEG-74), Ability Lunar Cycle: "Once during your
//! turn, if you have Solrock in play, you may discard a Basic Fighting Energy card from your
//! hand in order to use this Ability. Draw 3 cards." Poké Pad (POR-81): "Search your deck for a
//! Pokémon that doesn't have a Rule Box". The test-only Draw 4 Supporter: "Shuffle your hand
//! into your deck. Then, draw 4 cards."; Makuhita Draw Pokémon: "Once during your turn, if you
//! have Makuhita in play, you may draw 2 cards." The Bench holds 5 Pokémon.

use super::can_attack::best_line;
use super::draw_before_shuffle::{answer_at, reference};
use super::draws_on_pieces::{c, deck_size};
use super::free_thins::{any_of, at_least, drawn_from, odds_of};
use super::in_play_counts::{board, count};
use super::inert::{LUNATONE, SOLROCK};
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, MAKUHITA_DRAW_POKEMON};
use crate::engine::{Command, Pause, Session};
use crate::solver::{Place, Thinning};

const LEVELS: [Thinning; 3] = [Thinning::All, Thinning::NoSearches, Thinning::None];

/// The rules' answer at a level: its odds `expected`, never above the reference search's.
fn at(s: &Session<'static>, goal: &Goal, thinning: Thinning, expected: f64) -> Vec<String> {
    let answer = answer_at(s, goal, thinning);
    let odds = odds_of(&answer);
    let line = best_line(s, &answer);
    assert!(
        close(odds, expected),
        "{thinning:?}: {odds} vs {expected}, {line:?}"
    );
    assert!(odds <= reference(s, goal) + 1e-12, "{thinning:?}: {odds}");
    line
}

#[test]
fn a_basic_a_way_requires_in_play_is_benched_at_every_level_and_the_way_used() {
    // Makuhita Draw Pokémon Active, the Draw 4 Supporter and Makuhita in hand, 2 Riolu in the
    // deck. Its Ability requires Makuhita in play: Makuhita is benched, the Ability draws 2,
    // then the Draw 4 from what is left and the hand but the Supporter. Equal to the reference
    // search (22.9% for the goal in the hand), for a goal in the hand and one on the board, at
    // every thinning level (#118's line rules gave 15.2% without the bench).
    let s = board(
        MAKUHITA_DRAW_POKEMON,
        &[],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 2)],
    );
    let deck = deck_size(&s);
    let two = any_of(deck, 2, 2);
    let expected = two + (1.0 - two) * at_least(drawn_from(&s, 1), 2, 1);
    for goal in [in_hand(RIOLU, 1), count(&[RIOLU], 1, Place::InPlay)] {
        assert!(close(reference(&s, &goal), expected));
        for thinning in LEVELS {
            let line = at(&s, &goal, thinning, expected);
            assert_eq!(line[0], "bench Makuhita", "{thinning:?}: {line:?}");
            assert!(line[1].starts_with("UseAbility"), "{thinning:?}: {line:?}");
        }
    }
    println!("Makuhita Draw Pokémon board: {expected}");
}

#[test]
fn solrock_in_the_deck_is_searched_for_benched_and_lunar_cycle_used() {
    // Lunatone Active; the Draw 4 Supporter, Poké Pad and a Basic Fighting Energy in hand;
    // Solrock and one Mega Lucario ex (a Rule Box: Poké Pad can't find it) in the deck. "Mega
    // Lucario ex in hand": Poké Pad takes Solrock, Solrock is benched, Lunar Cycle draws 3 from
    // the deck less Solrock, then the Draw 4 from what is left and the hand but Poké Pad, the
    // Energy and the Supporter. At every thinning level: the search takes a card a way needs.
    let s = board(
        LUNATONE,
        &[],
        &[DRAW_4_SUPPORTER, POKE_PAD, FIGHTING],
        HARIYAMA,
        &[(SOLROCK, 1), (MEGA_LUCARIO_EX, 1)],
    );
    let deck = deck_size(&s) - 1;
    let hand = s.state().players[0].hand.len() as u32 - 3;
    let three = any_of(deck, 1, 3);
    let expected = three + (1.0 - three) * any_of(deck + hand, 1, 4);
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    for thinning in LEVELS {
        let line = at(&s, &goal, thinning, expected);
        assert_eq!(
            line[..4],
            [
                "Poké Pad",
                "(Solrock)",
                "bench Solrock",
                "UseAbility { pokemon: 1 }"
            ],
            "{thinning:?}: {line:?}"
        );
    }
}

/// Lunatone Active, 4 Makuhita benched: one spot left. The Draw 4 Supporter in hand and
/// Solrock drawn this turn; 3 Riolu and 4 Basic Fighting Energy in the deck.
fn one_spot() -> Session<'static> {
    let s = board(
        LUNATONE,
        &[MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA],
        &[DRAW_4_SUPPORTER],
        SOLROCK,
        &[(RIOLU, 3), (FIGHTING, 4)],
    );
    assert_eq!(s.state().players[0].bench.len(), 4);
    s
}

#[test]
fn the_requirement_loses_the_last_bench_spot_to_a_wanted_pokemon() {
    // One spot left, "Riolu in play" with none in play: the spot is the goal's, so Solrock
    // stays in the hand (and goes back with it) at every level, and the Draw 4 draws from the
    // deck and the hand but the Supporter.
    let s = one_spot();
    let goal = count(&[RIOLU], 1, Place::InPlay);
    let expected = at_least(drawn_from(&s, 0), 3, 1);
    for thinning in LEVELS {
        let line = at(&s, &goal, thinning, expected);
        assert!(!line.contains(&"bench Solrock".to_string()), "{line:?}");
    }
    // For a goal in the hand no spot is wanted: Solrock takes it, at every level. The Draw 4
    // from n, the deck and the hand but Solrock and the Supporter; with no Riolu but an Energy,
    // Lunar Cycle draws 3 from the n − 4 left.
    let goal = in_hand(RIOLU, 1);
    let n = drawn_from(&s, 1);
    let no_riolu_an_energy = (c(n - 3, 4) - c(n - 7, 4)) / c(n, 4);
    let expected = at_least(n, 3, 1) + no_riolu_an_energy * any_of(n - 4, 3, 3);
    for thinning in LEVELS {
        let line = at(&s, &goal, thinning, expected);
        assert_eq!(line[..2], ["bench Solrock", "Draw 4 Supporter"], "{line:?}");
    }
}

#[test]
fn a_requirement_already_met_proposes_no_play() {
    // Lunatone Active and Solrock benched: Lunar Cycle's requirement is met, so a second
    // Solrock in the hand is no requirement. At "No thinning" it stays in the hand; Lunar
    // Cycle is still used or kept as before.
    let s = board(
        LUNATONE,
        &[SOLROCK],
        &[DRAW_4_SUPPORTER, SOLROCK, FIGHTING],
        HARIYAMA,
        &[(RIOLU, 3)],
    );
    let goal = in_hand(RIOLU, 1);
    let answer = answer_at(&s, &goal, Thinning::None);
    assert!(odds_of(&answer) <= reference(&s, &goal) + 1e-12);
    let line = best_line(&s, &answer);
    assert!(!line.contains(&"bench Solrock".to_string()), "{line:?}");
}

#[test]
fn a_requirement_of_a_spent_way_proposes_no_play() {
    // Makuhita Draw Pokémon Active, Makuhita benched: the Ability is used (draw 2), then
    // Makuhita evolves into Hariyama, so no Makuhita is in play. The Ability is spent: a second
    // Makuhita in the hand is no requirement, and at "No thinning" it stays in the hand; the
    // Draw 4 draws from the deck and the hand but the Supporter.
    let mut s = board(
        MAKUHITA_DRAW_POKEMON,
        &[MAKUHITA],
        &[DRAW_4_SUPPORTER, MAKUHITA],
        HARIYAMA,
        &[(RIOLU, 2), (HARIYAMA, 0)],
    );
    let active = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::UseAbility { pokemon: active }).unwrap();
    while let Pause::Chance(_) = s.pause() {
        s.roll().unwrap();
    }
    let hariyama = crate::cards::testing::in_hand(&s, HARIYAMA)[0];
    let makuhita = s.state().players[0].bench[0].stack[0];
    s.submit(Command::Evolve {
        card: hariyama,
        onto: makuhita,
    })
    .unwrap();
    let riolu = 2 - crate::cards::testing::in_hand(&s, RIOLU).len() as u32;
    assert!(riolu > 0, "both Riolu drawn");
    let goal = in_hand(RIOLU, 1);
    let thinned = answer_at(&s, &goal, Thinning::All);
    assert!(
        close(odds_of(&thinned), at_least(drawn_from(&s, 1), riolu, 1)),
        "{}",
        odds_of(&thinned)
    );
    // Thinned, it is a free thin (no way left requires it).
    assert_eq!(best_line(&s, &thinned)[0], "bench Makuhita");
    let expected = at_least(drawn_from(&s, 0), riolu, 1);
    let line = at(&s, &goal, Thinning::None, expected);
    assert_eq!(line[..2], ["Draw 4 Supporter", "draw"], "{line:?}");
}

#[test]
fn solrock_is_benched_when_the_goal_is_missing_another_card_than_lunar_cycles_cost() {
    // Like Lucario node 65 but missing Mega Lucario ex, not a Fighting Energy: Riolu Active,
    // Lunatone benched, the Draw 4 Supporter and Solrock in hand, one Mega Lucario ex and 4
    // Basic Fighting Energy in the deck. "Mega Lucario ex in play": Lunar Cycle can help, so
    // Solrock is benched at every level and Lunar Cycle stays usable: with no Mega Lucario ex
    // but an Energy in the Draw 4 (from n, the deck and the hand but Solrock and the
    // Supporter), it draws 3 from the n − 4 left.
    let s = board(
        RIOLU,
        &[LUNATONE],
        &[DRAW_4_SUPPORTER, SOLROCK],
        HARIYAMA,
        &[(MEGA_LUCARIO_EX, 1), (FIGHTING, 4)],
    );
    let n = drawn_from(&s, 1);
    let no_lucario_an_energy = (c(n - 1, 4) - c(n - 5, 4)) / c(n, 4);
    let expected = any_of(n, 1, 4) + no_lucario_an_energy * any_of(n - 4, 1, 3);
    for goal in [
        count(&[MEGA_LUCARIO_EX], 1, Place::InPlay),
        in_hand(MEGA_LUCARIO_EX, 1),
    ] {
        for thinning in LEVELS {
            let line = at(&s, &goal, thinning, expected);
            assert_eq!(line[..2], ["bench Solrock", "Draw 4 Supporter"], "{line:?}");
        }
    }
}
