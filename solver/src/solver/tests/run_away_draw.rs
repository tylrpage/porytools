//! Rule 5 tries every drawing Ability (ticket M6b 38, `docs/solver.md`, "The line rules"): an
//! activated Ability whose script draws for its player, every effect classified, not only a
//! plain draw. What it does besides drawing runs in the engine and the line goes on from there.
//!
//! The cards, from their text: Dunsparce (PRE-79), Basic; Dudunsparce (PRE-80) evolves from
//! Dunsparce, Ability Run Away Draw: "Once during your turn, you may draw 3 cards. If you drew
//! any cards in this way, shuffle this Pokémon and all attached cards into your deck." Owner,
//! 2026-11-29: the Active can use it with an empty Bench, and its player then has no Pokémon in
//! play and loses. The test-only Draw 4 Supporter: "Shuffle your hand into your deck. Then,
//! draw 4 cards."

use super::drawing_abilities::equal_to_the_reference;
use super::inert::contents;
use super::line_rules::option_words;
use super::*;
use crate::engine::{Command, Session};
use crate::solver::{GoalAnswer, LineStep, OptionPlay};

/// Where Dudunsparce is, and what else is in play.
#[derive(Clone, Copy, PartialEq)]
enum At {
    /// On the Bench, Makuhita Active.
    Benched,
    /// Active, two Makuhita on the Bench (a Promote choice after it leaves).
    ActiveWithBench,
    /// Active, the Bench empty.
    ActiveAlone,
}

/// Going first, your turn 2: Dunsparce in play `at`, evolved into Dudunsparce this turn. In
/// hand 6 Psychic Energy (5 and `supporter`, if given). The Prizes, unknown to the player, and
/// both turns' draws are Psychic Energy; the deck holds 2 Riolu and 10 Psychic Energy (12
/// cards), so 18 cards are unseen, 2 of them Riolu.
fn dudunsparce(at: At, supporter: Option<&'static str>) -> Session<'static> {
    let mut list = vec![(DUNSPARCE, 1), (DUDUNSPARCE, 1), (RIOLU, 2), (PSYCHIC, 23)];
    let mut hand = vec![
        DUNSPARCE,
        DUDUNSPARCE,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let makuhita = match at {
        At::Benched => 1,
        At::ActiveWithBench => 2,
        At::ActiveAlone => 0,
    };
    if makuhita > 0 {
        list.push((MAKUHITA, makuhita));
        list[3].1 -= makuhita;
        for _ in 0..makuhita {
            hand.insert(if at == At::Benched { 0 } else { 1 }, MAKUHITA);
            hand.pop();
        }
    }
    if let Some(supporter) = supporter {
        list.push((supporter, 1));
        list[3].1 -= 1;
        hand.pop();
        hand.push(supporter);
    }
    let bench = if at == At::ActiveWithBench {
        2
    } else {
        usize::from(at == At::Benched)
    };
    let mut s = your_turn_1(contents(&list), &hand, bench, &[PSYCHIC; 6], PSYCHIC);
    next_turn(&mut s, PSYCHIC);
    let card = crate::cards::testing::in_hand(&s, DUDUNSPARCE)[0];
    let me = &s.state().players[0];
    let onto = if at == At::Benched {
        me.bench[0].stack[0]
    } else {
        me.active.as_ref().unwrap().stack[0]
    };
    s.submit(Command::Evolve { card, onto }).unwrap();
    assert_eq!(s.state().players[0].deck.size(), 12);
    s
}

#[test]
fn run_away_draw_draws_3_as_the_closed_form_and_the_reference_search() {
    // "Riolu in hand": no search, no Supporter. Run Away Draw draws 3 cards, any 3 of the 18
    // unseen as the player knows, with 2 Riolu, then shuffles Dudunsparce and Dunsparce into the
    // deck: 1 − C(16,3)/C(18,3) = 1 − (15·14)/(18·17).
    let closed_form = 1.0 - (15.0 * 14.0) / (18.0 * 17.0);
    // Used by the Active, a Makuhita is promoted after (which one doesn't change the goal).
    for at in [At::Benched, At::ActiveWithBench] {
        let s = dudunsparce(at, None);
        let GoalAnswer::Odds { odds, tree, .. } = equal_to_the_reference(&s, &in_hand(RIOLU, 1)) else {
            panic!("already true");
        };
        assert!(close(odds, closed_form), "{odds} vs {closed_form}");
        let LineStep::Command { command, .. } = &tree.root else {
            panic!("{:?}", tree.root);
        };
        assert!(matches!(command, Command::UseAbility { .. }), "{command:?}");
    }
}

#[test]
fn run_away_draw_active_with_an_empty_bench_loses_so_the_supporters_draw_wins() {
    // "Riolu in hand", Dudunsparce Active with an empty Bench and Draw 4 Supporter in hand. Run
    // Away Draw takes the player's last Pokémon out of play: the game is lost, whatever it drew
    // (0). The Supporter's line attaches a Psychic Energy first (a harmless play), shuffles the
    // other 5 in and draws 4 of 17: the 12 cards of the deck, k of them Riolu with chance
    // C(2,k)·C(16,12−k)/C(18,12), and the 5 Psychic. No Riolu: Σ_k P(k)·C(17−k,4)/C(17,4).
    // Keeping Run Away Draw for after it changes nothing: the game would end there too.
    let c = |n: u64, r: u64| -> f64 { (0..r).map(|i| (n - i) as f64 / (r - i) as f64).product() };
    let none: f64 = (0..=2)
        .map(|k| c(2, k) * c(16, 12 - k) / c(18, 12) * c(17 - k, 4) / c(17, 4))
        .sum();
    let closed_form = 1.0 - none;
    let s = dudunsparce(At::ActiveAlone, Some(crate::cards::testing::DRAW_4_SUPPORTER));
    let GoalAnswer::Odds { odds, tree, .. } = equal_to_the_reference(&s, &in_hand(RIOLU, 1)) else {
        panic!("already true");
    };
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    let options: Vec<_> = match &tree.root {
        LineStep::Options { options, .. } => options.iter().map(option_words).collect(),
        other => panic!("{other:?}"),
    };
    let used = options.iter().find(|o| o.0 == OptionPlay::UseAbility);
    assert_eq!(used.map(|o| o.2), Some(0.0), "{options:?}");
    assert_ne!(options[0].0, OptionPlay::UseAbility, "{options:?}");
}
