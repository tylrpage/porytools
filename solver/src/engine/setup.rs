//! The setup, from two decks to the start of turn 1, in the rulebook's order:
//! 1. The opening coin flip: player 0 calls it, and the winner chooses who goes first.
//! 2. Each player draws 7. A player with no Basic Pokémon mulligans (reveals the hand,
//!    shuffles it back, draws 7) until they have one. The passive opponent never mulligans.
//! 3. Each player places a Basic face down as their Active and up to the Bench limit face
//!    down on the Bench. The passive opponent's Active is the placeholder Pokémon.
//! 4. Each player sets out 6 Prize cards.
//! 5. A player whose opponent took more mulligans may draw up to that many extra cards, and
//!    put Basics drawn this way onto the Bench face down.
//! 6. Both players reveal their Pokémon.
//!
//! What comes next is worked out from the history (`next`), so a session opened at any
//! setup node goes on from there.

use crate::game::action::{ActionKind, ChangeKind, Coin, DeckPos, Loc, NewCard, Zone};
use crate::game::queries::bench_limit;
use crate::game::record::PLACEHOLDER;
use crate::game::{Id, Player, Viewer};

use super::{
    Chance, ChanceKind, Choice, ChoiceKind, Command, EngineError, Input, Outcome, Pause, Pick, Reason,
    Session,
};

/// Who calls the opening coin flip.
const CALLER: Player = 0;
const HAND: u32 = 7;
const PRIZES: u32 = 6;

/// One step of the setup: plain data, so a session can be cloned or held mid-setup.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    CallCoin,
    FlipCoin {
        caller: Player,
        call: Coin,
    },
    ChooseFirst {
        winner: Player,
    },
    OpeningHand {
        player: Player,
    },
    Mulligan {
        player: Player,
    },
    PlaceStart {
        player: Player,
    },
    /// A checked `PlaceStart` command.
    Place {
        player: Player,
        active: Id,
        bench: Vec<Id>,
    },
    SetPrizes {
        player: Player,
    },
    MulliganDraws {
        player: Player,
        extra: u32,
    },
    BenchDrawn {
        player: Player,
    },
    RevealStart,
    /// Cards from the top of the deck, to the hand (a draw) or the prizes.
    Cards {
        player: Player,
        count: u32,
        to: Zone,
    },
    Finish,
}

/// The next setup step, from the history; `None` once the setup is done.
pub(super) fn next(s: &Session) -> Option<Step> {
    let state = &s.state;
    let done = |f: &dyn Fn(&ActionKind) -> bool| state.history.iter().any(|h| f(&h.action.kind));
    let flip = state.history.iter().find_map(|h| match h.action.kind {
        ActionKind::OpeningCoinFlip { winner, .. } => Some(winner),
        _ => None,
    });
    if state.first_player.is_none() {
        return Some(match flip {
            None => Step::CallCoin,
            Some(winner) => Step::ChooseFirst { winner },
        });
    }
    for player in [0, 1] {
        if !done(&|k| *k == ActionKind::OpeningHand { player }) {
            return Some(Step::OpeningHand { player });
        }
    }
    let placed = |player| done(&|k| *k == ActionKind::PlaceStart { player });
    for player in [0, 1] {
        if !placed(player) && s.passive != Some(player) && !has_basic(s, player) {
            return Some(Step::Mulligan { player });
        }
    }
    for player in [0, 1] {
        if !placed(player) {
            return Some(Step::PlaceStart { player });
        }
    }
    for player in [0, 1] {
        if !done(&|k| *k == ActionKind::SetPrizes { player }) {
            return Some(Step::SetPrizes { player });
        }
    }
    if done(&|k| *k == ActionKind::RevealStart) {
        return None;
    }
    for player in [0, 1] {
        let p = player as usize;
        let extra = state.players[1 - p]
            .mulligans
            .saturating_sub(state.players[p].mulligans);
        let drew = done(&|k| matches!(k, ActionKind::MulliganDraws { player: q, .. } if *q == player));
        if extra > 0 && !drew && !s.declined[p] {
            return Some(Step::MulliganDraws { player, extra });
        }
    }
    Some(Step::RevealStart)
}

/// Whether the player's hand holds a Basic Pokémon. A hand the viewer doesn't fully know
/// counts as having one: the engine can't tell it to mulligan.
fn has_basic(s: &Session, player: Player) -> bool {
    let hand = &s.state.players[player as usize].hand;
    hand.iter().any(|&id| s.state.print_of(id).is_none())
        || hand
            .iter()
            .any(|&id| s.card(id).is_some_and(|c| c.is_basic_pokemon()))
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::CallCoin => {
            let choice = Choice {
                player: CALLER,
                kind: ChoiceKind::CallCoin,
                options: vec![Pick::Coin(Coin::Heads), Pick::Coin(Coin::Tails)],
                min: 1,
                max: 1,
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::FlipCoin { .. } => {
            let chance = Chance {
                kind: ChanceKind::CoinFlip,
                pool: Vec::new(),
            };
            s.wait(step, Pause::Chance(chance))
        }
        Step::ChooseFirst { winner } => {
            let choice = Choice {
                player: winner,
                kind: ChoiceKind::GoFirst,
                options: vec![Pick::Player(0), Pick::Player(1)],
                min: 1,
                max: 1,
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::OpeningHand { player } => {
            s.begin(ActionKind::OpeningHand { player })?;
            queue(s, [cards(player, HAND, Zone::Hand), Step::Finish]);
            Ok(None)
        }
        Step::Mulligan { player } => {
            s.begin(ActionKind::Mulligan { player })?;
            let hand = s.state.players[player as usize].hand.clone();
            let revealed = hand
                .iter()
                .filter_map(|&id| Some((id, s.state.print_of(id)?.to_string())))
                .collect();
            s.change(ChangeKind::Reveal {
                cards: revealed,
                to: Viewer::All,
            })?;
            s.change(ChangeKind::ToDeck {
                cards: hand,
                pos: DeckPos::Pool,
            })?;
            s.change(ChangeKind::Shuffle { player })?;
            queue(s, [cards(player, HAND, Zone::Hand), Step::Finish]);
            Ok(None)
        }
        Step::PlaceStart { player } if s.passive == Some(player) => {
            s.begin(ActionKind::PlaceStart { player })?;
            let id = s.new_id();
            s.change(ChangeKind::FromDeck {
                player,
                cards: vec![NewCard {
                    id,
                    card: Some(PLACEHOLDER.into()),
                }],
                to: at(Zone::Active),
                seen: None,
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::PlaceStart { player } => Ok(Some(Pause::Commands(player))),
        Step::Place {
            player,
            active,
            bench,
        } => {
            s.begin(ActionKind::PlaceStart { player })?;
            s.change(ChangeKind::Move {
                cards: vec![active],
                to: at(Zone::Active),
            })?;
            if !bench.is_empty() {
                s.change(ChangeKind::Move {
                    cards: bench,
                    to: at(Zone::Bench),
                })?;
            }
            s.finish()?;
            Ok(None)
        }
        Step::SetPrizes { player } => {
            s.begin(ActionKind::SetPrizes { player })?;
            queue(s, [cards(player, PRIZES, Zone::Prizes), Step::Finish]);
            Ok(None)
        }
        Step::MulliganDraws { player, extra } => {
            let choice = Choice {
                player,
                kind: ChoiceKind::MulliganDraws,
                options: (0..=extra).map(Pick::Count).collect(),
                min: 1,
                max: 1,
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::BenchDrawn { player } => {
            let drawn: Vec<Id> = s
                .building()
                .into_iter()
                .flat_map(|a| &a.changes)
                .flat_map(|c| match &c.kind {
                    ChangeKind::Draw { cards, .. } => cards.iter().map(|c| c.id).collect(),
                    _ => Vec::new(),
                })
                .collect();
            let basics: Vec<Pick> = drawn
                .into_iter()
                .filter(|&id| s.card(id).is_some_and(|c| c.is_basic_pokemon()))
                .map(Pick::Card)
                .collect();
            let room =
                bench_limit(&s.state, player).saturating_sub(s.state.players[player as usize].bench.len());
            if basics.is_empty() || room == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::BenchDrawnBasics,
                max: basics.len().min(room) as u32,
                options: basics,
                min: 0,
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::RevealStart => {
            s.begin(ActionKind::RevealStart)?;
            let revealed = s
                .state
                .players
                .iter()
                .flat_map(|p| p.active.iter().chain(&p.bench))
                .filter(|pk| pk.face_down)
                .flat_map(|pk| pk.stack.iter().chain(&pk.attached))
                .filter_map(|&id| Some((id, s.state.print_of(id)?.to_string())))
                .collect();
            s.change(ChangeKind::Reveal {
                cards: revealed,
                to: Viewer::All,
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::Cards { player, count, to } => {
            let deck = &s.state.players[player as usize].deck;
            match &deck.contents {
                Some(pool) => {
                    let chance = Chance {
                        kind: ChanceKind::Cards { player, count },
                        pool: pool.clone(),
                    };
                    s.wait(step, Pause::Chance(chance))
                }
                // Cards the viewer can't know (the passive opponent's): unknown instances.
                None => {
                    let new = (0..count).map(|_| (None::<String>, s.new_id())).collect();
                    put_cards(s, player, to, new)?;
                    Ok(None)
                }
            }
        }
        Step::Finish => {
            s.finish()?;
            Ok(None)
        }
    }
}

/// A paused step gets the driver's answer (already checked against its choice or chance).
pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    match (step, input) {
        (Step::CallCoin, Input::Picks(p)) => {
            let [Pick::Coin(call)] = p[..] else { unreachable!() };
            s.queue.push_front(Step::FlipCoin { caller: CALLER, call });
        }
        (Step::FlipCoin { caller, call }, Input::Outcome(Outcome::Coin(result))) => {
            let winner = if result == call { caller } else { 1 - caller };
            s.begin(ActionKind::OpeningCoinFlip { caller, call, winner })?;
            s.change(ChangeKind::CoinFlip { result })?;
            s.finish()?;
        }
        (Step::ChooseFirst { winner }, Input::Picks(p)) => {
            let [Pick::Player(first)] = p[..] else {
                unreachable!()
            };
            s.begin(ActionKind::ChooseFirst {
                player: winner,
                first,
            })?;
            s.finish()?;
        }
        (Step::MulliganDraws { player, .. }, Input::Picks(p)) => {
            let [Pick::Count(count)] = p[..] else {
                unreachable!()
            };
            if count == 0 {
                s.declined[player as usize] = true;
            } else {
                s.begin(ActionKind::MulliganDraws { player, count })?;
                queue(
                    s,
                    [
                        cards(player, count, Zone::Hand),
                        Step::BenchDrawn { player },
                        Step::Finish,
                    ],
                );
            }
        }
        (Step::BenchDrawn { .. }, Input::Picks(p)) => {
            let cards: Vec<Id> = p
                .iter()
                .map(|pick| match pick {
                    Pick::Card(id) => *id,
                    _ => unreachable!(),
                })
                .collect();
            if !cards.is_empty() {
                s.change(ChangeKind::Move {
                    cards,
                    to: at(Zone::Bench),
                })?;
            }
        }
        (Step::Cards { player, to, .. }, Input::Outcome(Outcome::Cards(prints))) => {
            let new = prints.into_iter().map(|p| (Some(p), s.new_id())).collect();
            put_cards(s, player, to, new)?;
        }
        (step, _) => unreachable!("{step:?} got an answer it didn't ask for"),
    }
    Ok(())
}

fn put_cards(
    s: &mut Session,
    player: Player,
    to: Zone,
    new: Vec<(Option<String>, Id)>,
) -> Result<(), EngineError> {
    let cards = new.into_iter().map(|(card, id)| NewCard { id, card }).collect();
    match to {
        Zone::Hand => s.change(ChangeKind::Draw { player, cards }),
        zone => s.change(ChangeKind::FromDeck {
            player,
            cards,
            to: at(zone),
            seen: None,
        }),
    }
}

/// Queues steps at the front, in order.
fn queue<const N: usize>(s: &mut Session, steps: [Step; N]) {
    for step in steps.into_iter().rev() {
        s.queue.push_front(step);
    }
}

fn cards(player: Player, count: u32, to: Zone) -> Step {
    Step::Cards { player, count, to }
}

fn at(zone: Zone) -> Loc {
    Loc { zone, player: None }
}

/// The `PlaceStart` candidates to check: each card in the hand as the Active. Any Bench is
/// checked on submit.
pub(super) fn place_start_candidates(s: &Session, player: Player) -> Vec<Command> {
    s.state.players[player as usize]
        .hand
        .iter()
        .map(|&id| Command::PlaceStart {
            active: Some(id),
            bench: Vec::new(),
        })
        .collect()
}

pub(super) fn check_place_start(
    s: &Session,
    player: Player,
    active: Option<Id>,
    bench: &[Id],
) -> Result<(), Reason> {
    let Some(active) = active else {
        return Err(Reason::NoActive);
    };
    let all: Vec<Id> = std::iter::once(active).chain(bench.iter().copied()).collect();
    for (i, id) in all.iter().enumerate() {
        if all[..i].contains(id) {
            return Err(Reason::NotAnOption);
        }
    }
    let hand = &s.state.players[player as usize].hand;
    for id in &all {
        if !hand.contains(id) {
            return Err(Reason::NotInHand);
        }
        if !s.card(*id).is_some_and(|c| c.is_basic_pokemon()) {
            return Err(Reason::NotBasic);
        }
    }
    if bench.len() > bench_limit(&s.state, player) {
        return Err(Reason::BenchFull);
    }
    Ok(())
}
