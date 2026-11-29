//! Engine setup against the passive opponent (ticket M4 02): the rulebook's setup from two
//! decks to the start of turn 1, through the engine's seams: a record node plus a command
//! gives actions or a rejection with its reason; a pending choice or chance plus an answer
//! (or a called outcome) gives actions. Every record the engine writes passes `check`.

mod common;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{
    ChanceKind, ChoiceKind, Command, EngineError, Opponent, Outcome, Pause, Pick, Reason, Session,
};
use porytools_solver::game::action::{ActionKind, Coin};
use porytools_solver::game::record::{Contents, PLACEHOLDER};
use porytools_solver::game::{self, Record, State};

/// Mega Lucario ex (a real list): Basics are Meowth ex, Solrock, Makuhita, Lunatone, Riolu.
const DECK: &str = "solver/tests/fixtures/live/mlucario-ceruledge.deck.txt";

fn deck() -> Contents {
    common::decklist(&common::read(&DECK.replacen("solver/", "", 1)))
}

fn strs(prints: &[&str]) -> Vec<String> {
    prints.iter().map(|p| p.to_string()).collect()
}

/// Seven cards with no Basic Pokémon (all Trainers from the list).
const NO_BASIC: [&str; 7] = [
    "MEG-119", "MEG-119", "MEG-119", "MEG-131", "MEG-131", "MEG-131", "POR-81",
];
/// Riolu, plus six Trainers.
const ONE_RIOLU: [&str; 7] = [
    "MEG-76", "MEG-119", "MEG-131", "POR-81", "POR-81", "MEG-114", "MEG-130",
];
/// Seven Basics: 3 Solrock, 2 Makuhita, 2 Lunatone.
const SEVEN_BASICS: [&str; 7] = [
    "MEG-75", "MEG-75", "MEG-75", "MEG-72", "MEG-72", "MEG-74", "MEG-74",
];

fn assert_checks(record: &Record) {
    let errors = game::check(record);
    assert!(errors.is_empty(), "{errors:?}");
}

/// Answers the coin call (heads) and who goes first (the winner goes first), and calls the
/// flip as heads: player 0 wins and goes first.
fn through_coin_flip(s: &mut Session) {
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(0)]).unwrap();
}

/// Whether the setup is done: the starting Pokémon are revealed. The engine goes straight on
/// into turn 1.
fn setup_done(s: &Session) -> bool {
    s.record()
        .nodes
        .iter()
        .any(|n| n.action.kind == ActionKind::RevealStart)
}

/// The state at the end of the setup (the `revealStart` node).
fn setup_end(s: &Session) -> State {
    let reveal = s
        .record()
        .nodes
        .iter()
        .position(|n| n.action.kind == ActionKind::RevealStart)
        .unwrap();
    game::fold(s.record(), Some(reveal)).unwrap()
}

/// A simple driver to the end of the setup: heads, the winner goes first, chance rolled, the
/// first Basic Active and the next Basics on the Bench up to its limit, every extra draw
/// taken.
fn drive(s: &mut Session) {
    while !setup_done(s) {
        match s.pause().clone() {
            Pause::Choice(c) => {
                let pick = match c.kind {
                    ChoiceKind::CallCoin => vec![Pick::Coin(Coin::Heads)],
                    ChoiceKind::GoFirst => vec![Pick::Player(c.player)],
                    ChoiceKind::MulliganDraws => vec![c.options.last().unwrap().clone()],
                    kind => unreachable!("{kind:?} isn't a setup choice"),
                };
                s.answer(&pick).unwrap();
            }
            Pause::Chance(_) => s.roll().unwrap(),
            Pause::Commands(_) => {
                let basics: Vec<u32> = s
                    .legal_commands()
                    .into_iter()
                    .filter(|(_, verdict)| verdict.is_ok())
                    .filter_map(|(cmd, _)| match cmd {
                        Command::PlaceStart { active, .. } => active,
                        _ => None,
                    })
                    .collect();
                let bench = basics[1..].iter().copied().take(5).collect();
                s.submit(Command::PlaceStart {
                    active: Some(basics[0]),
                    bench,
                })
                .unwrap();
            }
            p @ (Pause::Stopped(_) | Pause::Ended) => panic!("{p:?}"),
        }
    }
}

#[test]
fn a_fixed_seed_plays_the_whole_setup_and_repeats_it() {
    let cards = common::cards();
    let play = |seed| {
        let mut s = Session::new_game(&cards, deck(), Opponent::Passive, seed);
        drive(&mut s);
        s
    };
    let s = play(7);
    assert_eq!(s.record(), play(7).record());
    assert_checks(s.record());

    let state = &setup_end(&s);
    let me = &state.players[0];
    assert!(me.active.is_some());
    assert_eq!(me.prizes.len(), 6);
    let placed = 1 + me.bench.len();
    assert_eq!(me.hand.len() + placed + me.deck.size() as usize + 6, 60);
    assert!(me.active.iter().chain(&me.bench).all(|p| !p.face_down));

    // The passive opponent (owner ruling): a 60-card deck, the placeholder among them, so 7
    // unknown cards in hand, 6 prizes, 46 in the deck, and the placeholder as the Active.
    assert_eq!(s.record().start.players[1].deck.count, 60);
    let them = &state.players[1];
    assert_eq!((them.hand.len(), them.prizes.len(), them.deck.size()), (7, 6, 46));
    assert!(them.hand.iter().all(|id| state.print_of(*id).is_none()));
    let active = them.active.as_ref().unwrap();
    assert_eq!(state.print_of(active.stack[0]), Some(PLACEHOLDER));
    assert!(them.bench.is_empty());
    assert_eq!(state.turn, 0);
    assert!(state.first_player.is_some());

    let kinds: Vec<&ActionKind> = s.record().nodes.iter().map(|n| &n.action.kind).collect();
    assert!(matches!(kinds[0], ActionKind::OpeningCoinFlip { caller: 0, .. }));
    assert!(matches!(kinds[1], ActionKind::ChooseFirst { .. }));
    assert!(matches!(kinds.last().unwrap(), ActionKind::RevealStart));
}

#[test]
fn another_seed_deals_another_game() {
    let cards = common::cards();
    let mut a = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    let mut b = Session::new_game(&cards, deck(), Opponent::Passive, 2);
    drive(&mut a);
    drive(&mut b);
    assert_ne!(a.record(), b.record());
}

#[test]
fn the_coin_flip_winner_chooses_who_goes_first() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    let Pause::Choice(call) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!((call.kind, call.player), (ChoiceKind::CallCoin, 0));
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    assert!(matches!(s.pause(), Pause::Chance(c) if c.kind == ChanceKind::CoinFlip));
    s.call(Outcome::Coin(Coin::Tails)).unwrap();
    let flip = &s.record().nodes[0].action.kind;
    assert_eq!(
        flip,
        &ActionKind::OpeningCoinFlip {
            caller: 0,
            call: Coin::Heads,
            winner: 1
        }
    );
    let Pause::Choice(first) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!((first.kind, first.player), (ChoiceKind::GoFirst, 1));
    assert_eq!(first.options, vec![Pick::Player(0), Pick::Player(1)]);
    s.answer(&[Pick::Player(0)]).unwrap();
    assert_eq!(s.state().first_player, Some(0));
}

#[test]
fn a_hand_with_no_basic_is_a_mulligan_and_the_opponent_is_offered_the_extra_draws() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    through_coin_flip(&mut s);
    s.call(Outcome::Cards(strs(&NO_BASIC))).unwrap();
    s.call(Outcome::Cards(strs(&NO_BASIC))).unwrap();
    s.call(Outcome::Cards(strs(&ONE_RIOLU))).unwrap();
    let mulligans = s
        .record()
        .nodes
        .iter()
        .filter(|n| matches!(n.action.kind, ActionKind::Mulligan { player: 0 }))
        .count();
    assert_eq!(mulligans, 2);
    assert_eq!(s.state().players[0].mulligans, 2);

    let riolu = *s.state().players[0]
        .hand
        .iter()
        .find(|id| s.state().print_of(**id) == Some("MEG-76"))
        .unwrap();
    s.submit(Command::PlaceStart {
        active: Some(riolu),
        bench: vec![],
    })
    .unwrap();
    s.roll().unwrap(); // your prizes

    let Pause::Choice(extra) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!((extra.kind, extra.player), (ChoiceKind::MulliganDraws, 1));
    assert_eq!(
        extra.options,
        vec![Pick::Count(0), Pick::Count(1), Pick::Count(2)]
    );
    assert_eq!((extra.min, extra.max), (1, 1));
    s.answer(&[Pick::Count(2)]).unwrap();
    assert!(setup_done(&s));
    let draws = s
        .record()
        .nodes
        .iter()
        .find(|n| matches!(n.action.kind, ActionKind::MulliganDraws { .. }))
        .unwrap();
    assert_eq!(
        draws.action.kind,
        ActionKind::MulliganDraws { player: 1, count: 2 }
    );
    assert_eq!(s.state().players[1].hand.len(), 9);
    assert_checks(s.record());
}

#[test]
fn declining_the_extra_draws_draws_nothing() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    through_coin_flip(&mut s);
    s.call(Outcome::Cards(strs(&NO_BASIC))).unwrap();
    s.call(Outcome::Cards(strs(&ONE_RIOLU))).unwrap();
    drive_to_choice(&mut s, ChoiceKind::MulliganDraws);
    s.answer(&[Pick::Count(0)]).unwrap();
    assert!(setup_done(&s));
    assert_eq!(s.state().players[1].hand.len(), 7);
}

/// Runs the simple driver until a choice of this kind is pending.
fn drive_to_choice(s: &mut Session, kind: ChoiceKind) {
    while !matches!(s.pause(), Pause::Choice(c) if c.kind == kind) {
        match s.pause().clone() {
            Pause::Chance(_) => s.roll().unwrap(),
            Pause::Commands(_) => {
                let (cmd, _) = s.legal_commands().into_iter().find(|(_, v)| v.is_ok()).unwrap();
                s.submit(cmd).unwrap();
            }
            p => panic!("{p:?} before {kind:?}"),
        }
    }
}

/// A session at the placing of your start, with this opening hand.
fn placing<'c>(cards: &'c Cards, hand: &[&str]) -> Session<'c> {
    let mut s = Session::new_game(cards, deck(), Opponent::Passive, 1);
    through_coin_flip(&mut s);
    s.call(Outcome::Cards(strs(hand))).unwrap();
    assert!(matches!(s.pause(), Pause::Commands(0)), "{:?}", s.pause());
    s
}

fn hand_card(s: &Session, print: &str, nth: usize) -> u32 {
    let state = s.state();
    *state.players[0]
        .hand
        .iter()
        .filter(|id| state.print_of(**id) == Some(print))
        .nth(nth)
        .unwrap()
}

#[test]
fn placing_a_non_basic_or_no_active_is_rejected() {
    let cards = common::cards();
    let mut s = placing(&cards, &ONE_RIOLU);
    let riolu = hand_card(&s, "MEG-76", 0);
    let ultra_ball = hand_card(&s, "MEG-131", 0);
    let before = s.record().nodes.len();
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: Some(ultra_ball),
            bench: vec![]
        }),
        Err(Reason::NotBasic)
    );
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: Some(riolu),
            bench: vec![ultra_ball]
        }),
        Err(Reason::NotBasic)
    );
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: None,
            bench: vec![riolu]
        }),
        Err(Reason::NoActive)
    );
    assert_eq!(
        s.record().nodes.len(),
        before,
        "a rejected command writes nothing"
    );

    s.submit(Command::PlaceStart {
        active: Some(riolu),
        bench: vec![],
    })
    .unwrap();
    // Yours, then the passive opponent's placeholder.
    let place = &s.record().nodes[before].action;
    assert_eq!(place.kind, ActionKind::PlaceStart { player: 0 });
    let active = s.state().players[0].active.as_ref().unwrap();
    assert_eq!(active.stack, vec![riolu]);
    assert!(active.face_down);
}

#[test]
fn a_bench_above_the_limit_is_rejected() {
    let cards = common::cards();
    let mut s = placing(&cards, &SEVEN_BASICS);
    let hand = s.state().players[0].hand.clone();
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: Some(hand[0]),
            bench: hand[1..].to_vec()
        }),
        Err(Reason::BenchFull)
    );
    s.submit(Command::PlaceStart {
        active: Some(hand[0]),
        bench: hand[1..6].to_vec(),
    })
    .unwrap();
    assert_eq!(s.state().players[0].bench.len(), 5);
}

#[test]
fn placing_a_card_twice_or_from_outside_the_hand_is_rejected() {
    let cards = common::cards();
    let mut s = placing(&cards, &SEVEN_BASICS);
    let hand = s.state().players[0].hand.clone();
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: Some(hand[0]),
            bench: vec![hand[0]]
        }),
        Err(Reason::NotAnOption)
    );
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: Some(999),
            bench: vec![]
        }),
        Err(Reason::NotInHand)
    );
}

#[test]
fn legal_commands_list_every_hand_card_and_why_a_non_basic_cannot_start() {
    let cards = common::cards();
    let s = placing(&cards, &ONE_RIOLU);
    let commands = s.legal_commands();
    assert_eq!(commands.len(), 7);
    for (cmd, verdict) in &commands {
        let Command::PlaceStart { active: Some(id), .. } = cmd else {
            panic!("{cmd:?}")
        };
        let expected = if s.state().print_of(*id) == Some("MEG-76") {
            Ok(())
        } else {
            Err(Reason::NotBasic)
        };
        assert_eq!(verdict, &expected, "{:?}", s.state().print_of(*id));
    }
}

#[test]
fn a_command_while_the_engine_waits_for_a_choice_is_rejected() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    assert_eq!(
        s.submit(Command::PlaceStart {
            active: None,
            bench: vec![]
        }),
        Err(Reason::NotNow)
    );
    assert!(s.legal_commands().is_empty());
}

#[test]
fn a_called_outcome_that_is_not_possible_is_rejected() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    through_coin_flip(&mut s);
    let Pause::Chance(chance) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!(chance.kind, ChanceKind::Cards { player: 0, count: 7 });
    assert_eq!(chance.pool.iter().map(|(_, n)| n).sum::<u32>(), 60);
    // Four Riolu, but the deck holds three.
    let four_riolu = [
        "MEG-76", "MEG-76", "MEG-76", "MEG-76", "MEG-119", "MEG-119", "MEG-119",
    ];
    assert_eq!(
        s.call(Outcome::Cards(strs(&four_riolu))),
        Err(Reason::NotPossible)
    );
    // A card that isn't in the deck at all.
    let pikachu = [
        "SVP-1", "MEG-76", "MEG-119", "MEG-119", "MEG-119", "MEG-131", "MEG-131",
    ];
    assert_eq!(s.call(Outcome::Cards(strs(&pikachu))), Err(Reason::NotPossible));
    // Six cards for a draw of seven, and a coin for a draw.
    assert_eq!(
        s.call(Outcome::Cards(strs(&ONE_RIOLU[..6]))),
        Err(Reason::NotPossible)
    );
    assert_eq!(s.call(Outcome::Coin(Coin::Heads)), Err(Reason::NotPossible));
    s.call(Outcome::Cards(strs(&ONE_RIOLU))).unwrap();
}

#[test]
fn a_choice_answer_outside_its_options_or_count_is_rejected() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    assert_eq!(s.answer(&[Pick::Player(0)]), Err(Reason::NotAnOption));
    assert_eq!(s.answer(&[]), Err(Reason::TooFew));
    assert_eq!(
        s.answer(&[Pick::Coin(Coin::Heads), Pick::Coin(Coin::Tails)]),
        Err(Reason::TooMany)
    );
    assert_eq!(s.roll(), Err(Reason::NotNow));
    assert!(s.record().nodes.is_empty());
}

#[test]
fn a_called_node_is_marked_and_the_record_round_trips() {
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.roll().unwrap();
    let winner = match s.pause() {
        Pause::Choice(c) => c.player,
        p => panic!("{p:?}"),
    };
    s.answer(&[Pick::Player(winner)]).unwrap();
    s.call(Outcome::Cards(strs(&ONE_RIOLU))).unwrap();
    drive(&mut s);

    let nodes = &s.record().nodes;
    assert!(!nodes[0].called, "the coin flip was rolled");
    let hand = nodes
        .iter()
        .find(|n| n.action.kind == ActionKind::OpeningHand { player: 0 })
        .unwrap();
    assert!(hand.called);
    assert_eq!(nodes.iter().filter(|n| n.called).count(), 1);

    let json = s.record().to_json();
    assert!(json.contains("\"called\":true"));
    let back = Record::from_json(&json).unwrap();
    assert_eq!(&back, s.record());
    assert_checks(&back);
}

#[test]
fn a_session_opened_at_a_record_node_plays_on_as_a_branch() {
    let cards = common::cards();
    let mut first = Session::new_game(&cards, deck(), Opponent::Passive, 3);
    drive(&mut first);
    let record = first.record().clone();
    let at = record
        .nodes
        .iter()
        .position(|n| n.action.kind == ActionKind::OpeningHand { player: 1 })
        .unwrap();

    // Opened after the opponent's opening hand, the engine goes on from there: your
    // mulligan check, then placing your start.
    let mut s = Session::at(&cards, record.clone(), Some(at), Some(1), 9).unwrap();
    while !matches!(s.pause(), Pause::Commands(0)) {
        s.roll().unwrap();
    }
    let basic = s
        .legal_commands()
        .into_iter()
        .find(|(_, v)| v.is_ok())
        .map(|(c, _)| c)
        .unwrap();
    s.submit(basic).unwrap();
    let new = &s.record().nodes[record.nodes.len()..];
    assert_eq!(new[0].parent, Some(Some(at)), "a branch from that node");
    assert!(new[1..].iter().all(|n| n.parent.is_none()));
    drive(&mut s);
    assert_eq!(&s.record().nodes[..record.nodes.len()], &record.nodes[..]);
    assert_checks(s.record());
}

#[test]
fn basics_from_the_extra_draws_stay_in_hand() {
    // Two real decks: the opponent's opening hand is called with no Basic, so you draw an
    // extra card. Owner ruling: a Basic drawn this way stays in hand; it can't be Benched
    // during the setup.
    let cards = common::cards();
    let mut s = Session::new_game(&cards, deck(), Opponent::Deck(deck()), 1);
    through_coin_flip(&mut s);
    s.call(Outcome::Cards(strs(&ONE_RIOLU))).unwrap(); // yours
    s.call(Outcome::Cards(strs(&NO_BASIC))).unwrap(); // theirs
    s.call(Outcome::Cards(strs(&ONE_RIOLU))).unwrap(); // their mulligan
    for _ in 0..2 {
        let Pause::Commands(_) = s.pause() else {
            panic!("{:?}", s.pause())
        };
        let (cmd, _) = s.legal_commands().into_iter().find(|(_, v)| v.is_ok()).unwrap();
        s.submit(cmd).unwrap();
    }
    s.roll().unwrap();
    s.roll().unwrap();
    let Pause::Choice(extra) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!(
        (extra.kind, extra.player, extra.options.len()),
        (ChoiceKind::MulliganDraws, 0, 2)
    );
    s.answer(&[Pick::Count(1)]).unwrap();
    s.call(Outcome::Cards(strs(&["MEG-75"]))).unwrap(); // Solrock
    assert!(setup_done(&s));
    let me = &s.state().players[0];
    assert!(me.bench.is_empty());
    assert_eq!(me.hand.len(), 7, "6 left after placing Riolu, and Solrock");
    let draws = s
        .record()
        .nodes
        .iter()
        .find(|n| matches!(n.action.kind, ActionKind::MulliganDraws { .. }))
        .unwrap();
    assert_eq!(draws.action.changes.len(), 1, "just the draw");
    assert_checks(s.record());
}

#[test]
fn a_deck_with_no_basic_stops_at_the_step_limit() {
    let cards = common::cards();
    let trainers: Contents = vec![("MEG-119".into(), 4), ("MEG-131".into(), 56)];
    let mut s = Session::new_game(&cards, trainers, Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(0)]).unwrap();
    let mut rolls = 0;
    while let Pause::Chance(_) = s.pause() {
        s.roll().unwrap();
        rolls += 1;
    }
    assert_eq!(s.pause(), &Pause::Stopped(EngineError::StepLimit));
    assert!(rolls > 100, "mulliganed {rolls} times");
    assert_eq!(s.roll(), Err(Reason::NotNow));
}

#[test]
fn an_opening_hand_has_the_chance_of_drawing_its_cards_in_that_order() {
    let cards = common::cards();
    let deck: Contents = vec![("MEG-76".into(), 4), ("MEE-14".into(), 56)];
    let mut s = Session::new_game(&cards, deck, Opponent::Passive, 1);
    through_coin_flip(&mut s);
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    // A Riolu first, then 6 Fighting Energy: 4/60 · 56/59 · 55/58 · 54/57 · 53/56 · 52/55 · 51/54.
    let mut hand = vec!["MEG-76"];
    hand.extend(["MEE-14"; 6]);
    let expected =
        4.0 / 60.0 * 56.0 / 59.0 * 55.0 / 58.0 * 54.0 / 57.0 * 53.0 / 56.0 * 52.0 / 55.0 * 51.0 / 54.0;
    assert!((chance.probability(&Outcome::Cards(strs(&hand))) - expected).abs() < 1e-12);
    // Seven Riolu can't be drawn from four.
    assert_eq!(chance.probability(&Outcome::Cards(strs(&["MEG-76"; 7]))), 0.0);
}
