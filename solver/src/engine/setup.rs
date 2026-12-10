//! The setup, from two decks to the start of turn 1, in the rulebook's order:
//! 1. The opening coin flip: player 0 calls it, and the winner chooses who goes first.
//! 2. Each player draws 7. A player with no Basic Pokémon mulligans (reveals the hand,
//!    shuffles it back, draws 7) until they have one. The passive opponent never mulligans.
//! 3. Each player places a Basic face down as their Active and up to the Bench limit face
//!    down on the Bench. The passive opponent's Active is the placeholder Pokémon.
//! 4. Each player sets out 6 Prize cards.
//! 5. A player whose opponent took more mulligans may draw up to that many extra cards. They
//!    stay in hand (owner ruling): Basics drawn this way can't be Benched during the setup.
//! 6. Both players reveal their Pokémon.
//!
//! What comes next is worked out from the history (`next`), so a session opened at any
//! setup node goes on from there.

use crate::game::action::{ActionKind, ChangeKind, Coin, DeckPos, Loc, NewCard, Zone};
use crate::game::queries::bench_limit;
use crate::game::record::Contents;
use crate::game::record::PLACEHOLDER;
use crate::game::state::Deck;
use crate::game::{Id, Player, Viewer};

use super::{
    Chance, ChanceKind, Choice, ChoiceKind, Command, EngineError, Input, Outcome, Pause, Pick, Reason,
    Session, Step,
};

/// Who calls the opening coin flip.
const CALLER: Player = 0;
const HAND: u32 = 7;
const PRIZES: u32 = 6;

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
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::FlipCoin { .. } => {
            let chance = Chance {
                kind: ChanceKind::CoinFlip,
                pool: Vec::new(),
                unknown: None,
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
                only: Vec::new(),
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
                only: Vec::new(),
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
            let from_pool = from_pool(deck, count);
            if to != Zone::Hand && from_pool < count {
                // Only draws take known deck cards; setup deals prizes from a shuffled deck.
                return Err(EngineError::Unsupported(
                    "cards from a known deck top or bottom, but not to the hand",
                ));
            }
            // In a record from the player's view, their prizes are dealt face down.
            let face_down = to == Zone::Prizes && s.record.viewpoint == Viewer::Player(player);
            match &deck.contents {
                _ if from_pool == 0 => {
                    s.queue.push_front(Step::DeckCards {
                        player,
                        count,
                        to,
                        new: Vec::new(),
                    });
                    Ok(None)
                }
                // Known top and bottom cards aren't random: the chance is for the pool's part.
                Some(pool) if !face_down => {
                    let chance = Chance {
                        kind: ChanceKind::Cards {
                            player,
                            count: from_pool,
                        },
                        pool: pool.clone(),
                        unknown: None,
                    };
                    s.wait(step, Pause::Chance(chance))
                }
                // A draw from your own deck whose contents you don't know: a chance from what
                // you knew.
                None if to == Zone::Hand
                    && let Some(chance) = s.unknown_draw(player, from_pool)? =>
                {
                    s.wait(step, Pause::Chance(chance))
                }
                // Cards the viewer can't know (the passive opponent's, your face-down prizes):
                // unknown instances.
                _ => {
                    let new = (0..from_pool).map(|_| (None::<String>, s.new_id())).collect();
                    s.queue.push_front(Step::DeckCards {
                        player,
                        count,
                        to,
                        new,
                    });
                    Ok(None)
                }
            }
        }
        Step::DeckCards {
            player,
            count,
            to,
            ref new,
        } => match bottom_cards(s, player, count, new.len(), None)? {
            Ok(bottom) => {
                let new = new.clone();
                put_cards(s, player, to, count, new, bottom)?;
                Ok(None)
            }
            Err(chance) => s.wait(step, Pause::Chance(chance)),
        },
        Step::Finish => {
            s.finish()?;
            Ok(None)
        }
        step => unreachable!("{step:?} isn't a setup step"),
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
                queue(s, [cards(player, count, Zone::Hand), Step::Finish]);
            }
        }
        (Step::Cards { player, count, to }, Input::Outcome(Outcome::Cards(prints))) => {
            let new = prints.into_iter().map(|p| (Some(p), s.new_id())).collect();
            s.queue.push_front(Step::DeckCards {
                player,
                count,
                to,
                new,
            });
        }
        (
            Step::DeckCards {
                player,
                count,
                to,
                new,
            },
            Input::Outcome(Outcome::Cards(prints)),
        ) => {
            let Ok(bottom) = bottom_cards(s, player, count, new.len(), Some(&prints))? else {
                unreachable!("the picks settle the group")
            };
            put_cards(s, player, to, count, new, bottom)?;
        }
        (step, _) => unreachable!("{step:?} got an answer it didn't ask for"),
    }
    Ok(())
}

/// How many of `count` cards from the top of a deck come from its pool: none until the known
/// top cards run out, and the known bottom cards only once the pool has.
fn from_pool(deck: &Deck, count: u32) -> u32 {
    count.saturating_sub(deck.top.len() as u32).min(deck.count)
}

/// The known bottom cards a draw of `count` takes past its known top cards and `from_pool`
/// pool cards: whole groups from the top down, then part of the next group. Which cards of a
/// group with no order is a chance by print (`Err`), unless `picks` names them or they're
/// all alike to the viewer.
fn bottom_cards(
    s: &Session,
    player: Player,
    count: u32,
    from_pool: usize,
    picks: Option<&[String]>,
) -> Result<Result<Vec<Id>, Chance>, EngineError> {
    let deck = &s.state.players[player as usize].deck;
    let from_top = (count as usize).min(deck.top.len());
    let count = (count as usize - from_top - from_pool).min(deck.bottom.len());
    let mut taken = Vec::new();
    for group in deck.bottom_by_group() {
        let left = count - taken.len();
        if group.len() <= left {
            taken.extend_from_slice(group);
            continue;
        }
        if left == 0 {
            break;
        }
        let prints: Vec<Option<&str>> = group.iter().map(|&id| s.state.print_of(id)).collect();
        if prints.iter().all(|p| *p == prints[0]) {
            taken.extend_from_slice(&group[..left]);
            break;
        }
        if prints.contains(&None) {
            return Err(EngineError::Unsupported(
                "a draw of part of a bottom group with cards the viewer doesn't know",
            ));
        }
        let Some(picks) = picks else {
            let mut pool: Contents = Vec::new();
            for p in prints.into_iter().flatten() {
                match pool.iter_mut().find(|(q, _)| q == p) {
                    Some(entry) => entry.1 += 1,
                    None => pool.push((p.to_string(), 1)),
                }
            }
            return Ok(Err(Chance {
                kind: ChanceKind::Cards {
                    player,
                    count: left as u32,
                },
                pool,
                unknown: None,
            }));
        };
        let mut rest = group.to_vec();
        for pick in picks {
            let i = rest
                .iter()
                .position(|&id| s.state.print_of(id) == Some(pick.as_str()))
                .expect("a called outcome is possible");
            taken.push(rest.remove(i));
        }
        break;
    }
    Ok(Ok(taken))
}

/// `count` cards from the top of the player's deck: its known top cards, then `new` (the
/// pool's part, as new instances), then `bottom` (its known bottom cards the draw reaches).
fn put_cards(
    s: &mut Session,
    player: Player,
    to: Zone,
    count: u32,
    new: Vec<(Option<String>, Id)>,
    bottom: Vec<Id>,
) -> Result<(), EngineError> {
    let deck = &s.state.players[player as usize].deck;
    let from_top = (count as usize).min(deck.top.len());
    let known = |id: &Id| NewCard {
        id: *id,
        card: s.state.print_of(*id).map(str::to_string),
    };
    let cards = deck.top[..from_top]
        .iter()
        .map(known)
        .chain(new.into_iter().map(|(card, id)| NewCard { id, card }))
        .chain(bottom.iter().map(known))
        .collect();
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
pub(super) fn queue<const N: usize>(s: &mut Session, steps: [Step; N]) {
    for step in steps.into_iter().rev() {
        s.queue.push_front(step);
    }
}

pub(super) fn cards(player: Player, count: u32, to: Zone) -> Step {
    Step::Cards { player, count, to }
}

pub(super) fn at(zone: Zone) -> Loc {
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
