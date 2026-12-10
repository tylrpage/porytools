//! Queries: derived facts over the state and its history (`docs/game-format.md`, "State and
//! query registry"). Nothing here is stored; each function reads the table and the history.

use crate::card_data::{Card, Cards};
use crate::profile::profile;

use super::action::{ActionKind, ChangeKind, ConditionKind, Zone};
use super::record::{Contents, Id, Player};
use super::state::{Pokemon, State};

/// Whether `player` has looked at their whole deck by the end of global turn `turn` (any
/// `lookAtDeck` of theirs so far). From then on they know which cards are prized.
pub fn has_seen_deck(state: &State, player: Player, turn: u32) -> bool {
    profile!("query: has_seen_deck");
    state
        .history
        .iter()
        .take_while(|step| step.turn <= turn)
        .flat_map(|step| &step.action.changes)
        .any(|c| matches!(&c.kind, ChangeKind::LookAtDeck { player: p, .. } if *p == player))
}

/// The Pokémon in play (by their bottom card) that used their Ability this turn. A Pokémon
/// that evolved or left play since is a new Pokémon, which may use its Ability again.
pub fn abilities_used_this_turn(state: &State) -> Vec<Id> {
    profile!("query: abilities_used_this_turn");
    let turn: Vec<_> = state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .collect();
    let mut used = Vec::new();
    for pk in state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench)) {
        let ours = |id: &Id| pk.stack.contains(id);
        // Newest first: the first thing found decides.
        for step in &turn {
            // Its own Ability first: the Ability may move cards of it.
            if matches!(&step.action.kind, ActionKind::UseAbility { pokemon, .. } if ours(pokemon)) {
                used.push(pk.stack[0]);
                break;
            }
            // A card of it moved anywhere but around play, or a card evolved onto it.
            let renewed = step.action.changes.iter().any(|c| match &c.kind {
                ChangeKind::Move { cards, to } => match to.zone {
                    Zone::Stack { on } => ours(&on) || cards.iter().any(ours),
                    Zone::Active | Zone::Bench => false,
                    _ => cards.iter().any(ours),
                },
                ChangeKind::ToDeck { cards, .. } => cards.iter().any(ours),
                _ => false,
            });
            if renewed {
                break;
            }
        }
    }
    used
}

/// Every Ability use this turn, oldest first: the player, and the card that used it (the
/// Pokémon's top card then, even if it evolved or left play since). For limits on the
/// player rather than the Pokémon ("You can't use more than 1 Lunar Cycle Ability each
/// turn"): those go by the Ability's name, whatever happened to the Pokémon after (owner,
/// 2026-11-29).
pub fn ability_uses_this_turn(state: &State) -> Vec<(Player, Id)> {
    profile!("query: ability_uses_this_turn");
    // The cards of each Pokémon in play, bottom first, kept up to date through every card put
    // onto a stack (an `evolve`, or Rare Candy inside a `playCard`) and every card that
    // leaves play. A card played again after leaving play starts a new stack.
    let mut stacks: Vec<Vec<Id>> = Vec::new();
    let mut uses = Vec::new();
    for step in &state.history {
        if let ActionKind::UseAbility { player, pokemon } = &step.action.kind
            && step.turn == state.turn
        {
            let top = stacks
                .iter()
                .find(|stack| stack.contains(pokemon))
                .and_then(|stack| stack.last());
            uses.push((*player, *top.unwrap_or(pokemon)));
        }
        for change in &step.action.changes {
            let (cards, zone) = match &change.kind {
                ChangeKind::Move { cards, to } => (cards, Some(to.zone)),
                ChangeKind::ToDeck { cards, .. } => (cards, None),
                _ => continue,
            };
            for &card in cards {
                let in_play = stacks.iter().any(|stack| stack.contains(&card));
                match zone {
                    Some(Zone::Stack { on }) => {
                        stacks.iter_mut().for_each(|stack| stack.retain(|&c| c != card));
                        match stacks.iter_mut().find(|stack| stack.contains(&on)) {
                            Some(stack) => stack.push(card),
                            None => stacks.push(vec![on, card]),
                        }
                    }
                    // Into play from elsewhere, or moving around play.
                    Some(Zone::Active | Zone::Bench) => {
                        if !in_play {
                            stacks.push(vec![card]);
                        }
                    }
                    // Out of play.
                    _ => stacks.iter_mut().for_each(|stack| stack.retain(|&c| c != card)),
                }
            }
            stacks.retain(|stack| !stack.is_empty());
        }
    }
    uses
}

/// Whether the player has attached an Energy from their hand this turn (the once-per-turn
/// attachment, an `attachEnergy` action). Energy attached by effects doesn't count.
pub fn energy_attached_this_turn(state: &State, player: Player) -> bool {
    state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .any(|step| matches!(step.action.kind, ActionKind::AttachEnergy { player: p, .. } if p == player))
}

/// Whether the player has played a Supporter this turn (a `playCard` of a Supporter card).
pub fn supporter_played_this_turn(state: &State, cards: &Cards, player: Player) -> bool {
    played_this_turn(state, cards, player, Card::is_supporter)
}

/// Whether the player has played a Stadium this turn (a `playCard` of a Stadium card).
pub fn stadium_played_this_turn(state: &State, cards: &Cards, player: Player) -> bool {
    played_this_turn(state, cards, player, Card::is_stadium)
}

fn played_this_turn(state: &State, cards: &Cards, player: Player, kind: fn(&Card) -> bool) -> bool {
    state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .any(|step| match step.action.kind {
            ActionKind::PlayCard { player: p, card } if p == player => state
                .print_of(card)
                .and_then(|print| cards.of_print(print))
                .is_some_and(kind),
            _ => false,
        })
}

/// Whether the player has retreated this turn (a `retreat` action; switching by an effect
/// doesn't count).
pub fn retreated_this_turn(state: &State, player: Player) -> bool {
    state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .any(|step| matches!(step.action.kind, ActionKind::Retreat { player: p, .. } if p == player))
}

/// How many Pokémon fit on the player's Bench: 5 by the rules. Effects that change it (Area
/// Zero Underdepths) come with their cards.
pub fn bench_limit(_state: &State, _player: Player) -> usize {
    5
}

/// How many Tools fit on the Pokémon that `pokemon` is part of: 1 by the rules. Effects that
/// change it come with their cards.
pub fn tool_limit(_state: &State, _pokemon: Id) -> usize {
    1
}

/// How many Prize cards the player has left (Lillie's Determination: "exactly 6").
pub fn prizes_remaining(state: &State, player: Player) -> u32 {
    state.players[player as usize].prizes.len() as u32
}

/// What the player's unknown cards could be: `deck` (their deck at the start) less every
/// instance of theirs whose card is known, wherever it is. Unknown prizes, the deck's pool
/// and any other unknown card of theirs are among these.
pub fn unseen(state: &State, deck: &Contents, player: Player) -> Contents {
    profile!("query: unseen");
    let mut left = deck.clone();
    for info in state.cards.values().filter(|c| c.owner == player) {
        if let Some(entry) = info
            .card
            .as_ref()
            .and_then(|print| left.iter_mut().find(|(p, _)| p == print))
        {
            entry.1 = entry.1.saturating_sub(1);
        }
    }
    left.retain(|(_, n)| *n > 0);
    left
}

/// The global turn after whose Pokémon Checkup the Pokémon that `card` is part of recovers
/// from Paralyzed: the end of its owner's next turn after the one it was Paralyzed in (the
/// latest `condition` change that added it). `None` if it isn't in play or was never
/// Paralyzed.
pub fn paralysis_ends(state: &State, card: Id) -> Option<u32> {
    let pk = pokemon_of(state, card)?;
    let owner = state
        .players
        .iter()
        .position(|p| p.active.iter().chain(&p.bench).any(|q| q.stack == pk.stack))?
        as Player;
    let added = state
        .history
        .iter()
        .rev()
        .find(|step| {
            step.action.changes.iter().any(|c| {
                matches!(&c.kind, ChangeKind::Condition { pokemon, add: Some(ConditionKind::Paralyzed), .. }
                    if pk.stack.contains(pokemon))
            })
        })?
        .turn;
    // The owner's turns are the odd global turns if they went first, the even ones if not.
    let first = state.first_player?;
    let parity = if owner == first { 1 } else { 0 };
    let next = added + 1;
    Some(if next % 2 == parity { next } else { next + 1 })
}

/// The Pokémon in play that `card` is part of (any card of its stack).
fn pokemon_of(state: &State, card: Id) -> Option<&Pokemon> {
    state
        .players
        .iter()
        .flat_map(|p| p.active.iter().chain(&p.bench))
        .find(|pk| pk.stack.contains(&card))
}

/// When the Pokémon that `card` is part of came into play, and last evolved since then:
/// global turns, from the changes that moved its cards. Its bottom card coming into play from
/// anywhere outside play starts it; moving within play (a switch, a retreat) doesn't.
/// `entered_play_turn` and `last_evolved_turn` in one pass.
pub fn play_turns(state: &State, card: Id) -> Option<(u32, Option<u32>)> {
    profile!("query: play_turns");
    let pk = pokemon_of(state, card)?;
    let bottom = pk.stack[0];
    let ours = |id: &Id| pk.stack.contains(id);
    let mut in_play = false;
    let mut entered = None;
    let mut evolved = None;
    for step in &state.history {
        for change in &step.action.changes {
            // Whether the change moves any card of the Pokémon, and its bottom card.
            let (any, has_bottom, zone) = match &change.kind {
                ChangeKind::Move { cards, to } => {
                    (cards.iter().any(ours), cards.contains(&bottom), Some(to.zone))
                }
                ChangeKind::FromDeck { cards, to, .. } => (
                    cards.iter().any(|c| ours(&c.id)),
                    cards.iter().any(|c| c.id == bottom),
                    Some(to.zone),
                ),
                ChangeKind::ToDeck { cards, .. } => (cards.iter().any(ours), cards.contains(&bottom), None),
                _ => continue,
            };
            match zone {
                Some(Zone::Stack { on }) if ours(&on) && any => {
                    evolved = Some(step.turn);
                }
                _ if !has_bottom => {}
                Some(Zone::Active | Zone::Bench) => {
                    if !in_play {
                        in_play = true;
                        entered = Some(step.turn);
                        evolved = None;
                    }
                }
                Some(Zone::Stack { .. } | Zone::Attached { .. }) => {}
                _ => in_play = false,
            }
        }
    }
    Some((entered?, evolved))
}

/// Whether the Pokémon that `card` is part of devolved this turn: in one change, some cards of
/// its stack left for anywhere outside play while the rest stayed in play ("That Pokémon can't
/// evolve this turn", Strange Timepiece). Stacks are followed through the whole history, as in
/// `ability_uses_this_turn`.
pub fn devolved_this_turn(state: &State, card: Id) -> bool {
    profile!("query: devolved_this_turn");
    let Some(pk) = pokemon_of(state, card) else {
        return false;
    };
    let bottom = pk.stack[0];
    if !could_have_devolved(state) {
        return false;
    }
    let mut stacks: Vec<Vec<Id>> = Vec::new();
    let mut devolved = false;
    for step in &state.history {
        for change in &step.action.changes {
            let (cards, zone) = match &change.kind {
                ChangeKind::Move { cards, to } => (cards, Some(to.zone)),
                ChangeKind::ToDeck { cards, .. } => (cards, None),
                _ => continue,
            };
            match zone {
                Some(Zone::Stack { on }) => {
                    for &card in cards {
                        stacks.iter_mut().for_each(|stack| stack.retain(|&c| c != card));
                        match stacks.iter_mut().find(|stack| stack.contains(&on)) {
                            Some(stack) => stack.push(card),
                            None => stacks.push(vec![on, card]),
                        }
                    }
                }
                Some(Zone::Active | Zone::Bench) => {
                    for &card in cards {
                        if !stacks.iter().any(|stack| stack.contains(&card)) {
                            stacks.push(vec![card]);
                            if card == bottom {
                                devolved = false;
                            }
                        }
                    }
                }
                Some(Zone::Attached { .. }) => {}
                _ => {
                    for stack in &mut stacks {
                        let before = stack.len();
                        stack.retain(|c| !cards.contains(c));
                        let left = stack.len() < before && !stack.is_empty();
                        if left && stack[0] == bottom && step.turn == state.turn {
                            devolved = true;
                        }
                    }
                    stacks.retain(|stack| !stack.is_empty());
                }
            }
        }
    }
    devolved
}

/// Whether any Pokémon could have devolved this turn (`devolved_this_turn`, a quick check
/// first): a card left play this turn while others of its stack stayed only if it was ever in
/// a stack of two or more, and every such card was moved onto a stack, or had one put onto it.
fn could_have_devolved(state: &State) -> bool {
    fn moved_out_of_play(kind: &ChangeKind) -> Option<&Vec<Id>> {
        match kind {
            ChangeKind::Move { cards, to } => match to.zone {
                Zone::Stack { .. } | Zone::Active | Zone::Bench | Zone::Attached { .. } => None,
                _ => Some(cards),
            },
            ChangeKind::ToDeck { cards, .. } => Some(cards),
            _ => None,
        }
    }
    let this_turn = || {
        state
            .history
            .iter()
            .rev()
            .take_while(|step| step.turn == state.turn)
            .flat_map(|step| &step.action.changes)
            .filter_map(|change| moved_out_of_play(&change.kind))
            .flatten()
    };
    if this_turn().next().is_none() {
        return false;
    }
    state
        .history
        .iter()
        .flat_map(|step| &step.action.changes)
        .any(|change| match &change.kind {
            ChangeKind::Move {
                cards,
                to:
                    super::action::Loc {
                        zone: Zone::Stack { on },
                        ..
                    },
            } => this_turn().any(|id| id == on || cards.contains(id)),
            _ => false,
        })
}

/// The global turn the Pokémon that `card` is part of came into play (0: placed during the
/// setup). Evolving and moving within play don't change it. `None` if it isn't in play.
pub fn entered_play_turn(state: &State, card: Id) -> Option<u32> {
    play_turns(state, card).map(|(entered, _)| entered)
}

/// The global turn the Pokémon that `card` is part of last evolved, since it came into play;
/// `None` if it hasn't (or isn't in play).
pub fn last_evolved_turn(state: &State, card: Id) -> Option<u32> {
    play_turns(state, card)?.1
}

/// The stack (bottom → top) of the Pokémon whose bottom card is `bottom`, as it was just before
/// the history's action at `index`: followed from the changes that moved cards into, onto and
/// out of play. Empty if it wasn't in play then.
pub fn stack_before(state: &State, bottom: Id, index: usize) -> Vec<Id> {
    profile!("query: stack_before");
    let mut stack: Vec<Id> = Vec::new();
    for step in &state.history[..index.min(state.history.len())] {
        for change in &step.action.changes {
            let Some((zone, moved)) = moved_cards(&change.kind) else {
                continue;
            };
            match zone {
                Some(Zone::Stack { on }) if stack.contains(&on) => {
                    stack.retain(|c| !moved.contains(*c));
                    stack.extend(moved.ids());
                }
                Some(Zone::Active | Zone::Bench) => {
                    if moved.contains(bottom) && stack.is_empty() {
                        stack.push(bottom);
                    }
                }
                Some(Zone::Attached { .. }) => {}
                _ => {
                    if moved.contains(bottom) {
                        stack.clear();
                    } else {
                        stack.retain(|c| !moved.contains(*c));
                    }
                }
            }
        }
    }
    stack
}

/// The cards a change moves, read in place: those of a `move` or `toDeck`, or the new cards
/// of a `fromDeck`.
#[derive(Clone, Copy)]
enum Moved<'a> {
    Ids(&'a [Id]),
    New(&'a [super::action::NewCard]),
}

impl Moved<'_> {
    fn contains(self, id: Id) -> bool {
        match self {
            Moved::Ids(ids) => ids.contains(&id),
            Moved::New(cards) => cards.iter().any(|c| c.id == id),
        }
    }

    fn ids(self) -> impl Iterator<Item = Id> {
        let (ids, new) = match self {
            Moved::Ids(ids) => (ids, &[][..]),
            Moved::New(cards) => (&[][..], cards),
        };
        ids.iter().copied().chain(new.iter().map(|c| c.id))
    }
}

/// The zone a change moves cards to (`None`: into the deck) and the cards, for a `move`,
/// `fromDeck` or `toDeck`.
fn moved_cards(kind: &ChangeKind) -> Option<(Option<Zone>, Moved<'_>)> {
    match kind {
        ChangeKind::Move { cards, to } => Some((Some(to.zone), Moved::Ids(cards))),
        ChangeKind::FromDeck { cards, to, .. } => Some((Some(to.zone), Moved::New(cards))),
        ChangeKind::ToDeck { cards, .. } => Some((None, Moved::Ids(cards))),
        _ => None,
    }
}

/// Whether the Pokémon that `card` is part of is its owner's Active and has stayed there,
/// neither evolving nor devolving, since the history's action at `index` (the boundary of a
/// lockout, `docs/engine.md`, "Lockouts"): after that action, no switch of its owner's Active,
/// no card put onto it, and no card it had then moved anywhere.
pub fn stayed_active_since(state: &State, card: Id, index: usize) -> bool {
    profile!("query: stayed_active_since");
    let Some(owner) = state
        .players
        .iter()
        .position(|p| p.active.as_ref().is_some_and(|pk| pk.stack.contains(&card)))
    else {
        return false;
    };
    let now = &state.players[owner].active.as_ref().expect("found").stack;
    let then = stack_before(state, now[0], index + 1);
    if then.is_empty() {
        return false;
    }
    let ours = |id: &Id| then.contains(id) || now.contains(id);
    state.history.iter().skip(index + 1).all(|step| {
        step.action.changes.iter().all(|change| match &change.kind {
            ChangeKind::Switch { player, .. } => *player as usize != owner,
            ChangeKind::Move { cards, to } => {
                !cards.iter().any(ours) && !matches!(to.zone, Zone::Stack { on } if ours(&on))
            }
            ChangeKind::FromDeck { to, .. } => !matches!(to.zone, Zone::Stack { on } if ours(&on)),
            ChangeKind::ToDeck { cards, .. } => !cards.iter().any(ours),
            _ => true,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};

    const ABRA: &str = "MEG-54";
    const ALAKAZAM: &str = "MEG-56"; // Stage 2, Psychic Draw
    const RARE_CANDY: &str = "MEG-125";
    const PSYCHIC: &str = "MEE-5";

    fn after_using_ability(s: &Session, pokemon: Id) -> State {
        with_action(s, ActionKind::UseAbility { player: 0, pokemon })
            .state()
            .clone()
    }

    fn deck() -> crate::game::record::Contents {
        vec![
            (ABRA.into(), 4),
            (ALAKAZAM.into(), 4),
            (RARE_CANDY.into(), 4),
            (PSYCHIC.into(), 48),
        ]
    }

    const HAND: [&str; 7] = [ABRA, RARE_CANDY, ALAKAZAM, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];

    #[test]
    fn a_stage_2_put_on_by_rare_candy_is_the_card_that_used_the_ability() {
        let mut s = your_turn_1(deck(), &HAND, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
        let alakazam = in_hand(&s, ALAKAZAM)[0];
        let candy = in_hand(&s, RARE_CANDY)[0];
        s.submit(Command::PlayCard { card: candy }).unwrap();

        let state = after_using_ability(&s, abra);
        assert_eq!(ability_uses_this_turn(&state), vec![(0, alakazam)]);
        // The Pokémon is named by its bottom card.
        assert_eq!(abilities_used_this_turn(&state), vec![abra]);
    }

    #[test]
    fn a_pokemon_evolved_by_rare_candy_after_using_its_ability_is_a_new_pokemon() {
        let mut s = your_turn_1(deck(), &HAND, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
        let candy = in_hand(&s, RARE_CANDY)[0];
        let mut s = with_action(
            &s,
            ActionKind::UseAbility {
                player: 0,
                pokemon: abra,
            },
        );
        assert_eq!(abilities_used_this_turn(s.state()), vec![abra]);
        s.submit(Command::PlayCard { card: candy }).unwrap();

        assert_eq!(abilities_used_this_turn(s.state()), Vec::<Id>::new());
        // The use this turn was Abra's.
        assert_eq!(ability_uses_this_turn(s.state()), vec![(0, abra)]);
    }

    #[test]
    fn a_basic_played_again_after_its_pokemon_moved_out_of_play_is_the_card_that_used_the_ability() {
        // A benched Abra becomes Alakazam (Rare Candy); Alakazam goes to the discard pile
        // (as a Knock Out would put it), Abra comes back to the hand (as Night Stretcher
        // would) and is played again. It's a new Pokémon: its Ability use is Abra's.
        let hand = [ABRA, ABRA, RARE_CANDY, ALAKAZAM, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 1, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let benched = s.state().players[0].bench[0].stack[0];
        let alakazam = in_hand(&s, ALAKAZAM)[0];
        let candy = in_hand(&s, RARE_CANDY)[0];
        s.submit(Command::PlayCard { card: candy }).unwrap();
        while let crate::engine::Pause::Choice(c) = s.pause().clone() {
            let pick = c
                .options
                .iter()
                .find(|p| **p == crate::engine::Pick::Card(benched))
                .unwrap_or(&c.options[0])
                .clone();
            s.answer(&[pick]).unwrap();
        }
        assert_eq!(s.state().players[0].bench[0].stack, [benched, alakazam]);
        let to = |zone| crate::game::action::Loc { zone, player: None };
        let mut s = with_changes(
            &s,
            vec![
                ChangeKind::Move {
                    cards: vec![alakazam, benched],
                    to: to(Zone::Discard),
                },
                ChangeKind::Move {
                    cards: vec![benched],
                    to: to(Zone::Hand),
                },
            ],
        );
        s.submit(Command::PlayBasic { card: benched }).unwrap();

        let state = after_using_ability(&s, benched);
        assert_eq!(ability_uses_this_turn(&state), vec![(0, benched)]);
    }

    #[test]
    fn a_pokemon_back_to_the_hand_and_played_again_may_use_its_ability_again() {
        // A once-per-Pokémon limit (Psychic Draw) goes with the Pokémon in play: back in the
        // hand and played again, it's a new Pokémon (owner, 2026-11-29).
        let hand = [ABRA, ABRA, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let s = your_turn_1(deck(), &hand, 1, &[PSYCHIC; 6], PSYCHIC);
        let benched = s.state().players[0].bench[0].stack[0];
        let s = with_action(
            &s,
            ActionKind::UseAbility {
                player: 0,
                pokemon: benched,
            },
        );
        assert_eq!(abilities_used_this_turn(s.state()), vec![benched]);
        // Back to the hand in a later action (a stand-in node for the effect that did it).
        let s = with_action(&s, ActionKind::KnockOut { pokemon: benched });
        let mut s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: vec![benched],
                to: crate::game::action::Loc {
                    zone: Zone::Hand,
                    player: None,
                },
            }],
        );
        s.submit(Command::PlayBasic { card: benched }).unwrap();
        assert_eq!(abilities_used_this_turn(s.state()), Vec::<Id>::new());
    }
}
