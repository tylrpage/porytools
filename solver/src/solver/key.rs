//! Position keys for the search's speed-ups (`docs/solver.md`, "Search"): what a position of
//! the turn player's turn is, up to which instance is which. Cards of the same print in the
//! same place are interchangeable, so a key names cards by print, never by instance, and
//! lists unordered places (the hand, the discard pile, the prizes, the Bench) sorted.
//!
//! A key covers everything that can change what follows: the whole table (each deck's known
//! top and bottom, its pool's count and contents), the facts the rules read from the history
//! (what each player did this turn, when each Pokémon in play came into play and last
//! evolved, which used its Ability, who has looked at their deck), and, before the player's
//! first deck search, what they knew of their deck (draws and searches are chances from it).
//! The history before the node the search starts from is the same for every position of the
//! search, so its other facts are left out.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::card_data::Cards;
use crate::engine::{Command, Pick, Session};
use crate::game::action::ConditionKind;
use crate::game::queries::{
    abilities_used_this_turn, ability_uses_this_turn, energy_attached_this_turn, has_seen_deck,
    paralysis_ends, play_turns, retreated_this_turn, stadium_played_this_turn, supporter_played_this_turn,
};
use crate::game::state::{Phase, Pokemon};
use crate::game::{self, Id, Player, State};

/// A position's key, or a card's or command's class: plain numbers, prints interned.
pub(super) type Key = Vec<u32>;

const NONE: u32 = u32::MAX;
const UNKNOWN: u32 = u32::MAX - 1;
const END: u32 = u32::MAX - 2;

/// Where a card is, for its class.
#[derive(Clone, Copy)]
enum Place {
    Hand = 1,
    Discard,
    Active,
    Bench,
    /// Anywhere else: the card is its own class.
    Other,
}

pub(super) struct Keys<'a> {
    cards: &'a Cards,
    prints: RefCell<HashMap<String, u32>>,
}

/// One Pokémon in play, described by print and by what the rules read about it.
struct Described {
    stack: Vec<Id>,
    attached: Vec<Id>,
    key: Key,
}

/// A position's table, read once for its key and its classes.
pub(super) struct Table {
    /// Per player: Active, then the Bench (sorted by description).
    pokemon: [Vec<(Place, Described)>; 2],
}

impl<'a> Keys<'a> {
    pub(super) fn new(cards: &'a Cards) -> Keys<'a> {
        Keys {
            cards,
            prints: RefCell::new(HashMap::new()),
        }
    }

    fn print(&self, state: &State, id: Id) -> u32 {
        match state.print_of(id) {
            None => UNKNOWN,
            Some(print) => {
                let mut prints = self.prints.borrow_mut();
                let next = prints.len() as u32;
                *prints.entry(print.to_string()).or_insert(next)
            }
        }
    }

    fn prints_sorted(&self, state: &State, ids: &[Id]) -> Key {
        let mut out: Key = ids.iter().map(|&id| self.print(state, id)).collect();
        out.sort_unstable();
        out
    }

    fn named(&self, print: &str) -> u32 {
        let mut prints = self.prints.borrow_mut();
        let next = prints.len() as u32;
        *prints.entry(print.to_string()).or_insert(next)
    }

    /// The Pokémon in play, described.
    pub(super) fn table(&self, state: &State) -> Table {
        let used = abilities_used_this_turn(state);
        let describe = |pk: &Pokemon| {
            let mut key: Key = pk.stack.iter().map(|&id| self.print(state, id)).collect();
            key.push(END);
            key.extend(self.prints_sorted(state, &pk.attached));
            key.push(END);
            let bottom = pk.stack[0];
            let conditions = pk.conditions;
            let (entered, evolved) = match play_turns(state, bottom) {
                Some((entered, evolved)) => (Some(entered), evolved),
                None => (None, None),
            };
            key.extend([
                pk.counters,
                conditions.rotation.map_or(NONE, |c| c as u32),
                conditions.poisoned as u32,
                conditions.burned as u32,
                pk.face_down as u32,
                entered.unwrap_or(NONE),
                evolved.unwrap_or(NONE),
                used.contains(&bottom) as u32,
            ]);
            if conditions.rotation == Some(ConditionKind::Paralyzed) {
                key.push(paralysis_ends(state, bottom).unwrap_or(NONE));
            }
            Described {
                stack: pk.stack.clone(),
                attached: pk.attached.clone(),
                key,
            }
        };
        let side = |p: usize| {
            let me = &state.players[p];
            let mut out: Vec<(Place, Described)> =
                me.active.iter().map(|pk| (Place::Active, describe(pk))).collect();
            let mut bench: Vec<Described> = me.bench.iter().map(describe).collect();
            bench.sort_by(|a, b| a.key.cmp(&b.key));
            out.extend(bench.into_iter().map(|d| (Place::Bench, d)));
            out
        };
        Table {
            pokemon: [side(0), side(1)],
        }
    }

    /// The key of a position where `player` has a command to give. `None` if it can't be keyed.
    pub(super) fn position(&self, s: &Session, player: Player) -> Option<Key> {
        let state = s.state();
        let table = self.table(state);
        let mut key: Key = vec![
            match state.phase {
                Phase::Setup => 0,
                Phase::Play => 1,
                Phase::Ended => 2,
            },
            state.first_player.map_or(NONE, u32::from),
            state.turn,
            state.result.is_some() as u32,
            player as u32,
        ];
        key.extend(self.prints_sorted(state, &state.stadium));
        key.push(END);
        let mut uses: Vec<(u32, u32)> = ability_uses_this_turn(state)
            .into_iter()
            .map(|(p, id)| (p as u32, self.print(state, id)))
            .collect();
        uses.sort_unstable();
        key.extend(uses.into_iter().flat_map(|(p, c)| [p, c]));
        key.push(END);
        for p in 0..2u8 {
            let me = &state.players[p as usize];
            key.extend(me.deck.top.iter().map(|&id| self.print(state, id)));
            key.push(END);
            key.extend(me.deck.bottom.iter().map(|&id| self.print(state, id)));
            key.push(END);
            key.push(me.deck.count);
            match &me.deck.contents {
                None => key.push(NONE),
                Some(contents) => {
                    let mut pool: Vec<(u32, u32)> = contents
                        .iter()
                        .filter(|(_, n)| *n > 0)
                        .map(|(print, n)| (self.named(print), *n))
                        .collect();
                    pool.sort_unstable();
                    key.extend(pool.into_iter().flat_map(|(c, n)| [c, n]));
                }
            }
            key.push(END);
            for pile in [&me.hand, &me.discard, &me.prizes, &me.lost_zone] {
                key.extend(self.prints_sorted(state, pile));
                key.push(END);
            }
            key.extend(me.pending.iter().map(|&id| self.print(state, id)));
            key.push(END);
            key.extend([
                me.mulligans,
                has_seen_deck(state, p, state.turn) as u32,
                energy_attached_this_turn(state, p) as u32,
                supporter_played_this_turn(state, self.cards, p) as u32,
                stadium_played_this_turn(state, self.cards, p) as u32,
                retreated_this_turn(state, p) as u32,
            ]);
            for (place, d) in &table.pokemon[p as usize] {
                key.push(*place as u32);
                key.extend(&d.key);
            }
            key.push(END);
        }
        // Before their first deck search, what the player knew of their deck isn't all on the
        // table: which cards they saw go into it.
        if !has_seen_deck(state, player, state.turn) {
            let node = state.history.last().map(|step| step.node);
            let known = game::knowledge(s.record(), node, player).ok()?;
            if let Some(own) = &known.players[player as usize].own_deck {
                for list in [&own.known_in_deck, &own.not_seen_yet] {
                    let mut pool: Vec<(u32, u32)> =
                        list.iter().map(|(print, n)| (self.named(print), *n)).collect();
                    pool.sort_unstable();
                    key.extend(pool.into_iter().flat_map(|(c, n)| [c, n]));
                    key.push(END);
                }
                key.extend([own.unnamed_prizes, own.split_deck, own.split_prizes]);
            }
        }
        Some(key)
    }

    /// A card's class: cards of the same class are interchangeable. Cards of the same print in
    /// the hand or the discard pile, attached to Pokémon described alike, or Pokémon in play
    /// described alike (by the same card of their stacks).
    pub(super) fn card(&self, state: &State, table: &Table, id: Id) -> Key {
        for (p, me) in state.players.iter().enumerate() {
            let place = if me.hand.contains(&id) {
                Place::Hand
            } else if me.discard.contains(&id) {
                Place::Discard
            } else {
                continue;
            };
            return vec![place as u32, p as u32, self.print(state, id)];
        }
        for (p, side) in table.pokemon.iter().enumerate() {
            for (place, d) in side {
                let mut key = vec![*place as u32, p as u32];
                key.extend(&d.key);
                if let Some(i) = d.stack.iter().position(|&c| c == id) {
                    key.extend([END, i as u32]);
                    return key;
                }
                if d.attached.contains(&id) {
                    key.extend([NONE, self.print(state, id)]);
                    return key;
                }
            }
        }
        vec![Place::Other as u32, id]
    }

    /// A command's class: commands of the same class lead to positions with the same key.
    pub(super) fn command(&self, state: &State, table: &Table, command: &Command) -> Key {
        let card = |id: Id| self.card(state, table, id);
        let mut key: Key;
        match command {
            Command::PlaceStart { active, bench } => {
                key = vec![0];
                key.extend(active.map_or(vec![NONE], card));
                let mut classes: Vec<Key> = bench.iter().map(|&id| card(id)).collect();
                classes.sort();
                for c in classes {
                    key.push(END);
                    key.extend(c);
                }
            }
            Command::PlayBasic { card: c } => {
                key = vec![1];
                key.extend(card(*c));
            }
            Command::AttachEnergy { card: c, onto } => {
                key = vec![2];
                key.extend(card(*c));
                key.push(END);
                key.extend(card(*onto));
            }
            Command::PlayCard { card: c } => {
                key = vec![3];
                key.extend(card(*c));
            }
            Command::Evolve { card: c, onto } => {
                key = vec![4];
                key.extend(card(*c));
                key.push(END);
                key.extend(card(*onto));
            }
            Command::Retreat { to } => {
                key = vec![5];
                key.extend(card(*to));
            }
            Command::UseAbility { pokemon } => {
                key = vec![6];
                key.extend(card(*pokemon));
            }
            Command::Attack { attack } => key = vec![7, *attack as u32],
            Command::EndTurn => key = vec![8],
        }
        key
    }

    /// A command as its own class (copies not collapsed).
    pub(super) fn command_exactly(&self, command: &Command) -> Key {
        match command {
            Command::PlaceStart { active, bench } => {
                let mut key = vec![0, active.unwrap_or(NONE)];
                key.extend(bench);
                key
            }
            Command::PlayBasic { card } => vec![1, *card],
            Command::AttachEnergy { card, onto } => vec![2, *card, *onto],
            Command::PlayCard { card } => vec![3, *card],
            Command::Evolve { card, onto } => vec![4, *card, *onto],
            Command::Retreat { to } => vec![5, *to],
            Command::UseAbility { pokemon } => vec![6, *pokemon],
            Command::Attack { attack } => vec![7, *attack as u32],
            Command::EndTurn => vec![8],
        }
    }

    /// A pick's class, for collapsing copies in a choice: only cards in the hand or the
    /// discard pile, or attached Energy, which no step waiting in the effect names. Pokémon
    /// and anything else stay their own class.
    pub(super) fn pick(&self, state: &State, table: &Table, pick: &Pick) -> Key {
        match pick {
            Pick::Card(id) => {
                let class = self.card(state, table, *id);
                let in_pile = class[0] == Place::Hand as u32 || class[0] == Place::Discard as u32;
                let attached = table
                    .pokemon
                    .iter()
                    .flatten()
                    .any(|(_, d)| d.attached.contains(id));
                if in_pile || attached {
                    class
                } else {
                    vec![Place::Other as u32, *id]
                }
            }
            Pick::Print(print) => vec![1, self.named(print)],
            Pick::Coin(coin) => vec![2, *coin as u32],
            Pick::Player(p) => vec![3, *p as u32],
            Pick::Count(n) => vec![4, *n],
        }
    }
}
