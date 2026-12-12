//! The rules engine (`docs/engine.md`). An engine **session** holds the fold's state at a
//! record node, a queue of steps, and whatever it is waiting for: a choice, a chance, or a
//! player's command. The session never mutates the state itself: steps turn into record
//! actions with changes, which the fold applies, and each finished action becomes a node of
//! the session's record. The session itself is never part of the record.
//!
//! So far the engine plays the setup (`setup.rs`) and turns with evolving, retreating and
//! attacks (`turn.rs`), and Items, Supporters, Abilities and attack effects from their card
//! files (`effect.rs`), against the passive opponent or a second decklist.

#[cfg(test)]
mod checkup_knock_outs;
pub mod continuous;
pub mod damage;
mod effect;
#[cfg(test)]
mod exact_draws;
#[cfg(test)]
mod knock_outs;
#[cfg(test)]
mod known_bottom_group;
#[cfg(test)]
mod known_cards_search;
#[cfg(test)]
mod known_deck_order;
pub mod lockout;
mod rng;
#[cfg(test)]
mod second_attack;
mod setup;
mod trigger;
mod turn;
#[cfg(test)]
mod unknown_deck;

use std::collections::VecDeque;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::{Card, Cards};
use crate::game::action::Zone;
use crate::game::action::{Action, ActionKind, Change, ChangeKind, Coin, ConditionKind, Note};
use crate::game::fold::{apply_change, begin_action, face_down_now, finish_action};
use crate::game::knowledge::{OwnDeck, PrizeWeights, after_deck_search, own_deck_with_weights};
use crate::game::queries::has_seen_deck;
use crate::game::record::{
    Contents, FORMAT, Node, PLACEHOLDER, PlayerInfo, Source, Start, StartDeck, StartPlayer, VERSION,
};
use crate::game::state::Phase;
use crate::game::{self, Id, Player, Print, Record, State, Viewer};
use crate::profile::profile;

pub use continuous::{
    Amount, ContinuousEffect, ContinuousKind, CostChange, InPlay, KnockedOutBy, ModifierKind, Prevented,
    Prizes, Restriction, Role, Target, ValueKind, modified_cost,
};
pub use effect::{
    Condition, Count, CountersOn, DamageCount, Each, Effect, Filter, Flips, Property, Stage, Type, Whose,
    skips_stage_1,
};
pub use lockout::{Locked, Lockout, Lockouts};
pub use rng::Rng;
pub use trigger::Trigger;

/// Steps one command (or the setup) may run before the engine stops with an error instead
/// of looping forever.
pub const STEP_LIMIT: u32 = 1000;

/// The passive opponent's deck: 59 unknown cards plus the placeholder Pokémon, which their
/// `placeStart` takes out as the Active (owner ruling: the deck is 60 cards, as any deck).
pub const PASSIVE_DECK: u32 = 60;

/// One step of the engine: plain data, so a session can be cloned or held mid-effect.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    // The setup (`setup.rs`).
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
    RevealStart,
    /// Cards from the top of the deck, to the hand (a draw) or the prizes.
    Cards {
        player: Player,
        count: u32,
        to: Zone,
    },
    /// `Cards` once the pool's part is known (`new`): the known bottom cards it reaches, a
    /// chance first when it takes part of a group with no order.
    DeckCards {
        player: Player,
        count: u32,
        to: Zone,
        new: Vec<(Option<String>, Id)>,
    },
    Finish,
    // Turns (`turn.rs`).
    /// The start of the player's turn, with the draw for turn.
    StartTurn {
        player: Player,
    },
    /// The turn player's commands; the passive opponent ends the turn.
    Main {
        player: Player,
    },
    PlayBasic {
        player: Player,
        card: Id,
    },
    AttachEnergy {
        player: Player,
        card: Id,
        onto: Id,
    },
    Evolve {
        player: Player,
        card: Id,
        onto: Id,
    },
    /// A checked retreat: asks which Energy pays the Retreat Cost, when there's a choice.
    Retreat {
        player: Player,
        to: Id,
    },
    /// The retreat, with the Energy discarded for it.
    PayRetreat {
        player: Player,
        to: Id,
        energy: Vec<Id>,
    },
    /// A checked attack: `attack`, then the Confusion flip if the attacker is Confused.
    Attack {
        player: Player,
        attack: u8,
    },
    /// A Confused attacker's coin flip: heads, the attack goes ahead; tails, 3 damage
    /// counters on itself and nothing else.
    ConfusionFlip {
        player: Player,
        attack: u8,
    },
    /// The attack's damage, then its text's steps.
    Resolve {
        player: Player,
        attack: u8,
    },
    EndTurn {
        player: Player,
    },
    /// Pokémon Checkup after the player's turn: the Special Conditions block, as one
    /// `checkup` action when it does anything; then the next player's turn.
    Checkup {
        player: Player,
    },
    /// Damage counters placed during Checkup: 1 for Poisoned, 2 for Burned.
    CheckupCounters {
        pokemon: Id,
        count: u32,
    },
    /// A Checkup coin flip for Burned or Asleep: heads, the Pokémon recovers from it.
    CheckupFlip {
        pokemon: Id,
        condition: ConditionKind,
    },
    /// The Pokémon recovers from a Special Condition (Paralyzed, after its owner's next turn).
    Recover {
        pokemon: Id,
        condition: ConditionKind,
    },
    /// The check ladder after a complete action or Checkup: every Pokémon with damage at least
    /// its HP is Knocked Out, then the prizes owed are taken (`TakePrizes`), then the win check.
    KnockOuts,
    /// The player takes `count` of their Prize cards: a chance over their whole prize set.
    TakePrizes {
        player: Player,
        count: u32,
    },
    /// After the prizes are taken: a player who took their last wins. `took[p]`: player p took
    /// prizes in this check.
    WinCheck {
        took: [bool; 2],
    },
    /// The player has no Active: a Benched Pokémon of their choice becomes it.
    Promote {
        player: Player,
    },
    /// The player has no Pokémon in play: they lose.
    NoPokemon {
        player: Player,
    },
    // Card effects (`effect.rs`).
    /// A checked Item or Supporter: `playCard`, and the card to pending.
    PlayTrainer {
        player: Player,
        card: Id,
    },
    /// One step of a card's script.
    Effect {
        player: Player,
        effect: Effect,
    },
    /// A checked Stadium: `playCard`, into the Stadium spot, replacing the one in play.
    PlayStadium {
        player: Player,
        card: Id,
    },
    /// A checked Tool: which Pokémon gets it (a choice when more than one has room), then
    /// `playCard`, attached to it.
    PlayTool {
        player: Player,
        card: Id,
    },
    /// A checked activated Ability: `useAbility` of the Pokémon (by its bottom card).
    UseAbility {
        player: Player,
        pokemon: Id,
    },
    /// A checked use of the Stadium in play: `useStadium` of the card.
    UseStadium {
        player: Player,
        card: Id,
    },
    /// The player's triggered Abilities that fired at once (by bottom card): they choose which
    /// resolves first. `source` is the node of the action that fired them.
    OrderTriggers {
        player: Player,
        pokemon: Vec<Id>,
        source: usize,
    },
    /// A card's trigger (`when_damaged_by_an_attack`), resolving: `trigger` of the card, then
    /// its script.
    TriggerCard {
        player: Player,
        card: Id,
    },
    /// One triggered effect, resolving: a triggered Ability (by its Pokémon's bottom card)
    /// asks a "may" if it has one, then its script runs; a card's trigger (by the card) runs
    /// its script.
    Trigger {
        player: Player,
        pokemon: Id,
        source: usize,
    },
    /// A deck search, once the deck's pool is settled: the choice among what it found in
    /// `pool` (`effect` is the `Search`).
    SearchFound {
        player: Player,
        effect: Effect,
        pool: Contents,
    },
    /// Rare Candy, once the Basic is chosen: a Stage 2 from the hand onto it.
    Stage2Onto {
        player: Player,
        onto: Id,
    },
    /// An `Attach` or a `MoveAttached`, once its card is chosen: which Pokémon it goes onto
    /// (`effect` is the `Attach` or the `MoveAttached`).
    AttachOnto {
        player: Player,
        card: Id,
        effect: Effect,
    },
    /// A `Devolve`, once its Pokémon (by bottom card) is chosen: how far it devolves.
    DevolveTo {
        player: Player,
        pokemon: Id,
    },
    /// An `AttackDamage` counting heads: the next of its coin flips, with the heads so far;
    /// then the damage.
    DamageFlip {
        player: Player,
        per: u32,
        flips: Flips,
        heads: u32,
        flipped: u32,
    },
    /// The played card to the discard pile, ending the action.
    TrainerDone {
        player: Player,
        card: Id,
    },
}

/// Who the opponent (player 1) is in a game started from a decklist.
#[derive(Clone, Debug, PartialEq)]
pub enum Opponent {
    /// 59 unknown cards and the placeholder Pokémon as the Active; never mulligans.
    Passive,
    /// A second known decklist.
    Deck(Contents),
}

/// What the session is waiting for.
#[derive(Clone, Debug, PartialEq)]
pub enum Pause {
    Choice(Choice),
    Chance(Chance),
    /// A command from this player.
    Commands(Player),
    /// The game is over (`State::result`).
    Ended,
    /// The engine stopped with an error; nothing more can be played.
    Stopped(EngineError),
}

/// What the engine asks a player for partway through: pick between `min` and `max` of the
/// options, and when `only` isn't empty, one of its sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub player: Player,
    pub kind: ChoiceKind,
    pub options: Vec<Pick>,
    pub min: u32,
    pub max: u32,
    /// The only answers allowed, each a set of picks, when min and max can't say them: the
    /// `RetreatCost` choice's minimal sets when the Energy provide different numbers of units.
    /// Empty: every set of `min` to `max` options.
    pub only: Vec<Vec<Pick>>,
}

impl Choice {
    /// Whether the answer is one of `only` (in any order), or `only` is empty.
    pub fn allows(&self, picks: &[Pick]) -> bool {
        let same = |set: &Vec<Pick>| {
            set.len() == picks.len()
                && set.iter().all(|p| {
                    let times = |list: &[Pick]| list.iter().filter(|q| *q == p).count();
                    times(set) == times(picks)
                })
        };
        self.only.is_empty() || self.only.iter().any(same)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceKind {
    /// Heads or tails for the opening coin flip.
    CallCoin,
    /// The coin flip's winner picks who goes first.
    GoFirst,
    /// How many extra cards to draw for the opponent's extra mulligans.
    MulliganDraws,
    /// Which attached Energy to discard for the Active's Retreat Cost.
    RetreatCost,
    /// Which cards to discard for an effect (Ultra Ball's 2 other cards).
    Discard,
    /// Which of the cards a search found to take: from the deck one option per copy, by
    /// print; from the discard pile, by card.
    Search,
    /// Which of the player's Benched Pokémon (by its bottom card), e.g. to switch in.
    Benched,
    /// Which of the player's Pokémon in play (by its bottom card), e.g. Rare Candy's Basic.
    InPlay,
    /// Which card attached to the player's Pokémon (by card), e.g. the Basic Energy Energy
    /// Switch moves.
    Attached,
    /// Which Evolution card from the hand to evolve with (Rare Candy's Stage 2): one option
    /// per print.
    Evolution,
    /// Which of the opponent's Benched Pokémon (by its bottom card), e.g. to switch in with
    /// Boss's Orders.
    OpponentsBenched,
    /// Which Benched Pokémon (by its bottom card) becomes the player's new Active.
    Promote,
    /// "You may use this Ability": the one option is the Pokémon (by its bottom card); pick
    /// it to use the Ability, or nothing not to.
    May,
    /// Which of the player's triggered Abilities that fired at once resolves first (by the
    /// Pokémon's bottom card).
    TriggerOrder,
    /// How far a Pokémon devolves: the card of its stack left on top (the Evolution cards
    /// above it go to the hand).
    Devolve,
    /// Which mode of a "Choose 1" card runs: one option per mode offered, its index in the
    /// card file (`Pick::Count`).
    Mode,
}

/// One pick of a choice's answer. Crosses to the web in a line tree (as `ChoicePick`: the
/// import has its own `Pick`).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
#[ts(export, rename = "ChoicePick")]
pub enum Pick {
    Card(Id),
    /// A card in the deck's pool, which has no instance until it leaves the deck.
    Print(Print),
    Coin(Coin),
    Player(Player),
    Count(u32),
}

/// A step whose outcome is random. It's resolved by `roll` (seeded) or `call` (named).
#[derive(Clone, Debug, PartialEq)]
pub struct Chance {
    pub kind: ChanceKind,
    /// For cards: what the player's deck could give, `[print, count]`.
    pub pool: Contents,
    /// For a draw from a deck whose contents the player doesn't know, or the first search's
    /// prizes when seen cards went back into it: how likely each split of the prizes is.
    /// `None`: the pool is the deck, or (for the prizes) every set of the pool equally likely.
    pub unknown: Option<UnknownDeck>,
}

/// A deck whose contents the player doesn't know (`docs/engine.md`, "Draws from an unknown
/// deck"): the chance's pool is the deck and the unknown prizes together, and each split of
/// the prizes (how many of each print) weighs as `weights` says.
#[derive(Clone, Debug, PartialEq)]
pub struct UnknownDeck {
    /// How many of the pool are prizes; the rest is the deck.
    pub prizes: u32,
    pub weights: PrizeWeights,
}

/// The pool with each print's prize weights (`PrizeWeights`), for a chance over a deck whose
/// contents the player doesn't know. A split of the prizes weighs the product of its prints'
/// weights; given a split, the deck is the rest of the pool, each order equally likely.
struct Weighed {
    pool: Contents,
    prizes: u32,
    /// Per pool entry: the weight of k of that print prized, for k up to `prizes`.
    weights: Vec<Vec<f64>>,
    /// Every split's weight summed.
    all: f64,
}

impl Weighed {
    /// `None` for a pool that is the deck, or with even weights: then the deck is the pool
    /// less a random set of prizes, so a draw from it is a draw from the pool.
    fn of(chance: &Chance) -> Option<Weighed> {
        let unknown = chance.unknown.as_ref().filter(|u| !u.weights.0.is_empty())?;
        let weights = chance
            .pool
            .iter()
            .map(|(print, n)| {
                let listed = unknown.weights.0.iter().find(|(p, _)| p == print);
                (0..=unknown.prizes)
                    .map(|k| match listed {
                        Some((_, w)) if k <= *n => w.get(k as usize).copied().unwrap_or(0.0),
                        Some(_) => 0.0,
                        None => choose(*n, k),
                    })
                    .collect()
            })
            .collect();
        let mut weighed = Weighed {
            pool: chance.pool.clone(),
            prizes: unknown.prizes,
            weights,
            all: 0.0,
        };
        weighed.all = weighed.weight(&vec![0; chance.pool.len()]);
        Some(weighed)
    }

    fn deck(&self) -> u32 {
        total(&self.pool).saturating_sub(self.prizes)
    }

    /// The splits' weights summed, each times the ways to draw `drawn[i]` cards of each pool
    /// entry, in a given order, from the deck the split leaves: a product of polynomials in
    /// the prizes, cut at `prizes`.
    fn weight(&self, drawn: &[u32]) -> f64 {
        let top = self.prizes as usize;
        let mut sum = vec![0.0; top + 1];
        sum[0] = 1.0;
        for (i, (_, n)) in self.pool.iter().enumerate() {
            let mut next = vec![0.0; top + 1];
            for (k, w) in self.weights[i].iter().enumerate().filter(|(_, w)| **w > 0.0) {
                let ways = falling(n.saturating_sub(k as u32), drawn[i]);
                if ways == 0.0 {
                    continue;
                }
                for (j, s) in sum.iter().enumerate().take(top + 1 - k) {
                    next[j + k] += s * w * ways;
                }
            }
            sum = next;
        }
        sum[top]
    }

    /// How many of each pool entry `prints` holds; `None` when the pool hasn't them.
    fn counts(&self, prints: &[Print]) -> Option<Vec<u32>> {
        let mut counts = vec![0; self.pool.len()];
        for print in prints {
            let i = self.pool.iter().position(|(p, _)| p == print)?;
            counts[i] += 1;
        }
        Some(counts)
    }

    /// The chance of drawing cards with these counts, in a given order.
    fn ordered(&self, counts: &[u32]) -> f64 {
        let n: u32 = counts.iter().sum();
        let deck_ways = falling(self.deck(), n);
        if self.all == 0.0 || deck_ways == 0.0 {
            return 0.0;
        }
        self.weight(counts) / self.all / deck_ways
    }

    /// The chance of taking cards with these counts from the prizes: each split's weight
    /// times the ways to take them from it, over the ways to take that many of the prizes.
    fn taken(&self, counts: &[u32]) -> f64 {
        let n: u32 = counts.iter().sum();
        let top = self.prizes as usize;
        let mut sum = vec![0.0; top + 1];
        sum[0] = 1.0;
        for (i, w_i) in self.weights.iter().enumerate() {
            let mut next = vec![0.0; top + 1];
            for (k, w) in w_i.iter().enumerate().filter(|(_, w)| **w > 0.0) {
                let ways = choose(k as u32, counts[i]);
                if ways == 0.0 {
                    continue;
                }
                for (j, s) in sum.iter().enumerate().take(top + 1 - k) {
                    next[j + k] += s * w * ways;
                }
            }
            sum = next;
        }
        let all_ways = choose(self.prizes, n);
        if self.all == 0.0 || all_ways == 0.0 {
            return 0.0;
        }
        sum[top] / self.all / all_ways
    }

    /// The chance of a split of the prizes, as counts per pool entry.
    fn split(&self, counts: &[u32]) -> f64 {
        if counts.iter().sum::<u32>() != self.prizes {
            return 0.0;
        }
        let w: f64 = counts
            .iter()
            .enumerate()
            .map(|(i, &k)| self.weights[i].get(k as usize).copied().unwrap_or(0.0))
            .product();
        if self.all == 0.0 { 0.0 } else { w / self.all }
    }
}

impl Chance {
    /// For drawing the prizes of a deck the player doesn't know by rejection: per pool entry,
    /// how many of its copies may be prizes (the most its weights allow, all with even
    /// weights). Prizes picked evenly from those copies are a proposal that
    /// `prize_acceptance` accepts or not.
    pub fn prize_room(&self) -> Vec<u32> {
        match Weighed::of(self) {
            None => self.pool.iter().map(|(_, n)| *n).collect(),
            Some(weighed) => weighed
                .weights
                .iter()
                .zip(&self.pool)
                .map(|(w, (_, n))| (w.iter().rposition(|w| *w > 0.0).unwrap_or(0) as u32).min(*n))
                .collect(),
        }
    }

    /// The chance to accept a proposed split of the prizes (counts per pool entry, picked
    /// evenly from `prize_room`'s copies), so that the accepted splits come as often as their
    /// weight says: the weight over the proposal's, over the most that ratio can be. 1 with
    /// even weights.
    pub fn prize_acceptance(&self, counts: &[u32]) -> f64 {
        let Some(weighed) = Weighed::of(self) else {
            return 1.0;
        };
        let room = self.prize_room();
        let mut ratio = 1.0;
        for (i, w) in weighed.weights.iter().enumerate() {
            let over = |k: usize| w.get(k).copied().unwrap_or(0.0) / choose(room[i], k as u32);
            let most = (0..=room[i] as usize).map(over).fold(0.0, f64::max);
            if most > 0.0 {
                ratio *= over(counts[i] as usize) / most;
            }
        }
        ratio
    }
}

/// n (n − 1) … (n − k + 1): the ways to draw k of n in order.
fn falling(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64)
}

/// The ways to order a set with these counts.
fn orders_of(counts: &[u32]) -> f64 {
    let n: u32 = counts.iter().sum();
    counts.iter().fold(falling(n, n), |acc, &k| acc / falling(k, k))
}

fn total(pool: &Contents) -> u32 {
    pool.iter().map(|(_, n)| n).sum()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChanceKind {
    CoinFlip,
    /// `count` cards from the top of the player's deck.
    Cards {
        player: Player,
        count: u32,
    },
    /// A search of a deck whose contents the session doesn't know: which `count` of the
    /// player's unseen cards (the pool) aren't in the deck, the rest being the deck. These
    /// are their unknown prizes (and any other unknown card of theirs outside the deck).
    /// Rolled or called, as any chance.
    Prizes {
        player: Player,
        count: u32,
    },
    /// Which `count` of the player's Prize cards they take after a Knock Out: a set of cards
    /// from their whole prize set, as the viewer knows it (the pool: the prizes' prints, or for
    /// prizes known only by inference, the unseen cards with `unknown` saying how likely each
    /// split of them is).
    TakePrizes {
        player: Player,
        count: u32,
    },
}

/// A number in [0, 1) from the generator.
fn unit(rng: &mut Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

impl Chance {
    /// An outcome at random, each as likely as its chance (`rng` decides). `Session::roll`
    /// draws with the session's own.
    pub fn draw(&self, rng: &mut Rng) -> Outcome {
        if let (ChanceKind::Cards { count, .. }, Some(weighed)) = (&self.kind, Weighed::of(self)) {
            // One card at a time, each print as likely as the cards so far with it next.
            let mut counts = vec![0; self.pool.len()];
            let mut drawn = Vec::new();
            for _ in 0..*count {
                let now = weighed.ordered(&counts);
                let mut left = unit(rng) * now;
                let mut pick = None;
                for i in 0..self.pool.len() {
                    counts[i] += 1;
                    let p = weighed.ordered(&counts);
                    counts[i] -= 1;
                    if p > 0.0 {
                        pick = Some(i);
                        left -= p;
                        if left < 0.0 {
                            break;
                        }
                    }
                }
                let i = pick.expect("a card to draw");
                counts[i] += 1;
                drawn.push(self.pool[i].0.clone());
            }
            return Outcome::Cards(drawn);
        }
        if matches!(
            self.kind,
            ChanceKind::Prizes { .. } | ChanceKind::TakePrizes { .. }
        ) && self.unknown.is_some()
        {
            let mut left = unit(rng);
            let outcomes = self.outcomes();
            let last = outcomes.len() - 1;
            for (i, (outcome, p)) in outcomes.into_iter().enumerate() {
                left -= p;
                if left < 0.0 || i == last {
                    return outcome;
                }
            }
        }
        match &self.kind {
            ChanceKind::CoinFlip => Outcome::Coin(if rng.below(2) == 0 {
                Coin::Heads
            } else {
                Coin::Tails
            }),
            ChanceKind::Cards { count, .. }
            | ChanceKind::Prizes { count, .. }
            | ChanceKind::TakePrizes { count, .. } => {
                let mut deck: Vec<&Print> = self
                    .pool
                    .iter()
                    .flat_map(|(p, n)| std::iter::repeat_n(p, *n as usize))
                    .collect();
                let mut drawn = Vec::new();
                for _ in 0..*count {
                    let i = rng.below(deck.len());
                    drawn.push(deck.swap_remove(i).clone());
                }
                Outcome::Cards(drawn)
            }
        }
    }

    /// The chance of an outcome, over what the pool says the player could get: 0 for one
    /// that isn't possible.
    pub fn probability(&self, outcome: &Outcome) -> f64 {
        match (&self.kind, outcome) {
            (ChanceKind::CoinFlip, Outcome::Coin(_)) => 0.5,
            // The cards in order, one after another.
            (ChanceKind::Cards { count, .. }, Outcome::Cards(prints)) if prints.len() as u32 == *count => {
                match Weighed::of(self) {
                    Some(weighed) => weighed.counts(prints).map_or(0.0, |c| weighed.ordered(&c)),
                    None if within(prints, &self.pool) => {
                        let counts: Vec<u32> = self
                            .pool
                            .iter()
                            .map(|(p, _)| prints.iter().filter(|q| *q == p).count() as u32)
                            .collect();
                        let ways: f64 = self
                            .pool
                            .iter()
                            .zip(&counts)
                            .map(|((_, n), k)| falling(*n, *k))
                            .product();
                        ways / falling(total(&self.pool), *count)
                    }
                    None => 0.0,
                }
            }
            (
                ChanceKind::Prizes { count, .. } | ChanceKind::TakePrizes { count, .. },
                Outcome::Cards(prints),
            ) if prints.len() as u32 == *count && within(prints, &self.pool) => {
                let take = matches!(self.kind, ChanceKind::TakePrizes { .. });
                match Weighed::of(self) {
                    Some(weighed) if take => weighed.counts(prints).map_or(0.0, |c| weighed.taken(&c)),
                    Some(weighed) => weighed.counts(prints).map_or(0.0, |c| weighed.split(&c)),
                    // A set of cards, in any order: the ways to choose each print's copies over
                    // the ways to choose `count` of the pool.
                    None => {
                        let ways: f64 = self
                            .pool
                            .iter()
                            .map(|(print, n)| {
                                choose(*n, prints.iter().filter(|p| *p == print).count() as u32)
                            })
                            .product();
                        ways / choose(total(&self.pool), *count)
                    }
                }
            }
            _ => 0.0,
        }
    }

    /// Every outcome that can happen, each with its chance (the chances sum to 1). Cards come
    /// as one outcome per set of prints, in pool order: every `Cards` chance puts them where
    /// their order doesn't matter (the hand, or the prizes), so a draw's orders are one
    /// outcome, with the sum of their chances.
    pub fn outcomes(&self) -> Vec<(Outcome, f64)> {
        match self.kind {
            ChanceKind::CoinFlip => vec![
                (Outcome::Coin(Coin::Heads), 0.5),
                (Outcome::Coin(Coin::Tails), 0.5),
            ],
            ChanceKind::Cards { count, .. } => {
                let weighed = Weighed::of(self);
                sets(&self.pool, count)
                    .into_iter()
                    .map(|set| {
                        let prints = expand(&set);
                        let counts: Vec<u32> = self
                            .pool
                            .iter()
                            .map(|(p, _)| set.iter().find(|(q, _)| q == p).map_or(0, |(_, k)| *k))
                            .collect();
                        let ordered = match &weighed {
                            Some(weighed) => weighed.ordered(&counts),
                            None => self.probability(&Outcome::Cards(prints.clone())),
                        };
                        (Outcome::Cards(prints), orders_of(&counts) * ordered)
                    })
                    .filter(|(_, p)| *p > 0.0)
                    .collect()
            }
            ChanceKind::TakePrizes { count, .. } => sets(&self.pool, count)
                .into_iter()
                .map(|set| {
                    let outcome = Outcome::Cards(expand(&set));
                    let p = self.probability(&outcome);
                    (outcome, p)
                })
                .filter(|(_, p)| *p > 0.0)
                .collect(),
            ChanceKind::Prizes { count, .. } => {
                let weighed = Weighed::of(self);
                sets(&self.pool, count)
                    .into_iter()
                    .map(|set| {
                        let outcome = Outcome::Cards(expand(&set));
                        let p = match &weighed {
                            Some(weighed) => {
                                let counts: Vec<u32> = self
                                    .pool
                                    .iter()
                                    .map(|(p, _)| set.iter().find(|(q, _)| q == p).map_or(0, |(_, k)| *k))
                                    .collect();
                                weighed.split(&counts)
                            }
                            None => self.probability(&outcome),
                        };
                        (outcome, p)
                    })
                    .filter(|(_, p)| *p > 0.0)
                    .collect()
            }
        }
    }
}

/// Every set of `count` copies from the pool, as `[print, count]` in pool order.
fn sets(pool: &Contents, count: u32) -> Vec<Contents> {
    let Some(((print, n), rest)) = pool.split_first() else {
        return if count == 0 { vec![Vec::new()] } else { Vec::new() };
    };
    let mut out = Vec::new();
    for k in (0..=(*n).min(count)).rev() {
        for mut set in sets(&rest.to_vec(), count - k) {
            if k > 0 {
                set.insert(0, (print.clone(), k));
            }
            out.push(set);
        }
    }
    out
}

fn expand(set: &Contents) -> Vec<Print> {
    set.iter()
        .flat_map(|(p, n)| std::iter::repeat_n(p.clone(), *n as usize))
        .collect()
}

/// n choose k.
fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// A chance's outcome, as called.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
#[ts(export)]
pub enum Outcome {
    Coin(Coin),
    /// The cards, by print, in the order they come off the deck.
    Cards(Vec<Print>),
}

/// What a player asks the engine to do.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "command")]
#[ts(export)]
pub enum Command {
    /// Setup: the face-down Active and Bench, from the hand.
    PlaceStart {
        active: Option<Id>,
        bench: Vec<Id>,
    },
    /// A Basic Pokémon from the hand onto the Bench.
    PlayBasic {
        card: Id,
    },
    /// The turn's Energy attachment from the hand, onto one of your Pokémon in play.
    AttachEnergy {
        card: Id,
        onto: Id,
    },
    /// An Item or Supporter from the hand: its effect runs, then it goes to the discard pile.
    PlayCard {
        card: Id,
    },
    /// A Stage 1 or Stage 2 from the hand onto the Pokémon it evolves from.
    Evolve {
        card: Id,
        onto: Id,
    },
    /// Retreat the Active: discard Energy for its Retreat Cost (a choice of which), and this
    /// Benched Pokémon becomes the Active.
    Retreat {
        to: Id,
    },
    /// The Ability of one of your Pokémon in play (any card of it): its effect runs.
    UseAbility {
        pokemon: Id,
    },
    /// Use the Stadium in play ("Once during each player's turn, that player may …"): its
    /// script runs.
    UseStadium,
    /// The Active's attack at this position on its top card.
    Attack {
        attack: u8,
    },
    EndTurn,
}

/// Why a command, answer or called outcome was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The session isn't waiting for this (a command during a choice, a roll with no chance).
    NotNow,
    NotAnOption,
    TooFew,
    TooMany,
    /// A called outcome the deck can't give.
    NotPossible,
    NotInHand,
    NotBasic,
    NoActive,
    BenchFull,
    NotEnergy,
    /// Not one of the player's Pokémon in play.
    NotInPlay,
    EnergyAlreadyAttached,
    /// Not one of the player's Benched Pokémon.
    NotOnBench,
    /// A player can retreat once per turn.
    AlreadyRetreated,
    /// Too little Energy attached to the Active for its Retreat Cost.
    RetreatCostNotMet,
    /// The player going first can't attack or play a Supporter on their first turn.
    FirstTurnGoingFirst,
    /// A player can play one Supporter per turn.
    SupporterAlreadyPlayed,
    /// A player can play one Stadium per turn.
    StadiumAlreadyPlayed,
    /// A Stadium with the same name is in play.
    SameStadiumInPlay,
    /// No Stadium is in play to use.
    NoStadium,
    /// The Stadium in play has no effect a player uses, or its card file doesn't give it.
    StadiumUnsupported,
    /// "Once during each player's turn": the player already used the Stadium in play this
    /// turn.
    StadiumAlreadyUsed,
    /// Each of the player's Pokémon already has as many Tools as it can (one).
    NoRoomForTool,
    AttackCostNotMet,
    /// The card isn't an Evolution card that evolves from that Pokémon (its top card's name).
    DoesNotEvolveFrom,
    /// No player can evolve on their own first turn (global turns 1 and 2).
    FirstTurn,
    /// A Pokémon can't evolve the turn it was put into play.
    PutIntoPlayThisTurn,
    /// A Pokémon can't evolve again the turn it evolved.
    EvolvedThisTurn,
    /// A Pokémon devolved this turn can't evolve this turn (Strange Timepiece).
    DevolvedThisTurn,
    /// The Active Pokémon is Asleep: it can't attack or retreat.
    Asleep,
    /// The Active Pokémon is Paralyzed: it can't attack or retreat.
    Paralyzed,
    /// The engine can't run this attack's text yet: it has no card file effect.
    AttackUnsupported,
    /// The Pokémon's Ability has no effect yet: its card file doesn't give it.
    AbilityUnsupported,
    /// Playing a card from the hand: it isn't a Trainer card.
    NotATrainer,
    /// The card's text sets a condition for playing it that isn't met (Ultra Ball's 2 other
    /// cards to discard; Rare Candy's Basic that can evolve, with a Stage 2 in hand for it).
    ConditionNotMet,
    /// What both players can see shows the card's effect would do nothing (Buddy-Buddy
    /// Poffin with a full Bench, Switch with no Benched Pokémon, a search of an empty deck).
    WouldHaveNoEffect,
    /// The Pokémon's top card has no Ability.
    NoAbility,
    /// "Once during your turn": this Pokémon already used its Ability this turn.
    AbilityAlreadyUsed,
    /// "You can't use more than 1 Ability that has "Last-Ditch" in its name each turn": the
    /// player already used one this turn.
    NamedAbilityUsed,
    /// The Ability isn't used by a command: it fires by itself when its trigger happens
    /// (Meowth ex: when you play it from your hand onto your Bench).
    TriggeredAbility,
    /// A restriction that works says the Pokémon has no Abilities (Flutter Mane's Midnight
    /// Fluttering, on the opponent's Active).
    AbilitiesRemoved,
    /// A restriction that works takes away Abilities that require the Pokémon to Knock Out
    /// itself (Psyduck's Damp).
    KnockOutAbilityLost,
    /// A restriction that works says the player can't play ACE SPEC cards (Genesect's ACE
    /// Nullifier, with a Tool attached).
    AceSpecRestricted,
    /// A lockout from last turn's attack says the Pokémon can't use this attack (Mega Brave:
    /// "During your next turn, this Pokémon can't use Mega Brave"; the Defending Pokémon
    /// "can't attack").
    AttackLockedOut,
    /// A lockout from the opponent's last attack says the Defending Pokémon can't retreat.
    RetreatLockedOut,
    /// A lockout from the opponent's last attack says the player can't play Item cards.
    ItemsLockedOut,
    /// The player attacked this turn: only a second attack (Festival Lead) or ending the turn.
    AlreadyAttacked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    StepLimit,
    /// A card effect asked for something the engine can't do yet.
    Unsupported(&'static str),
    /// The fold rejected an action the engine wrote: a bug in the engine.
    Record(String),
}

/// An action being built: its changes are applied as they're added, and it becomes a node
/// when finished.
#[derive(Clone, Debug)]
struct Building {
    action: Action,
}

/// Where `Session::with_card_put` puts a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    /// Attached to the owner's Pokémon with this bottom card.
    Onto(Id),
    /// On top of the owner's Pokémon with this bottom card.
    Evolved(Id),
    /// A new Pokémon on the owner's Bench.
    Benched,
    /// The Stadium in play.
    Stadium,
    /// A Benched Pokémon of the owner's (`card` its bottom card) switched with their Active.
    Active,
}

#[derive(Debug)]
pub struct Session<'c> {
    cards: &'c Cards,
    placeholder: Card,
    passive: Option<Player>,
    record: Record,
    /// The node the state is at (`None`: the start).
    at: Option<usize>,
    state: State,
    queue: VecDeque<Step>,
    building: Option<Building>,
    /// The step waiting for the pending choice or chance.
    waiting: Option<Step>,
    pause: Pause,
    /// The next action's chance outcome was called.
    called: bool,
    /// The extra mulligan draws a player declined (they leave no action).
    declined: [bool; 2],
    /// The triggered Abilities a player chose not to use ("you may"), by the node that fired
    /// them and the Pokémon's bottom card (they leave no action).
    declined_triggers: Vec<(usize, Id)>,
    /// The player's own Prize cards they take go to their hand unseen (`take_prizes_unseen`).
    prizes_unseen: bool,
    next_id: Id,
    steps: u32,
    rng: Rng,
}

// By hand, so the profile (`crate::profile`) can time the record apart from the rest.
impl Clone for Session<'_> {
    fn clone(&self) -> Self {
        profile!("engine: clone the rest");
        let Session {
            cards,
            placeholder,
            passive,
            record,
            at,
            state,
            queue,
            building,
            waiting,
            pause,
            called,
            declined,
            declined_triggers,
            prizes_unseen,
            next_id,
            steps,
            rng,
        } = self;
        let record = {
            profile!("engine: clone the record");
            record.clone()
        };
        Session {
            cards,
            placeholder: placeholder.clone(),
            passive: *passive,
            record,
            at: *at,
            state: state.clone(),
            queue: queue.clone(),
            building: building.clone(),
            waiting: waiting.clone(),
            pause: pause.clone(),
            called: *called,
            declined: *declined,
            declined_triggers: declined_triggers.clone(),
            prizes_unseen: *prizes_unseen,
            next_id: *next_id,
            steps: *steps,
            rng: rng.clone(),
        }
    }
}

impl<'c> Session<'c> {
    /// A new game from a decklist (player 0) against `opponent` (player 1), with an
    /// all-seeing record.
    pub fn new_game(cards: &'c Cards, decklist: Contents, opponent: Opponent, seed: u64) -> Session<'c> {
        let deck = |contents: &Contents| StartDeck {
            count: contents.iter().map(|(_, n)| n).sum(),
            contents: Some(contents.clone()),
        };
        let (theirs, their_list, passive) = match &opponent {
            Opponent::Passive => (
                StartDeck {
                    count: PASSIVE_DECK,
                    contents: None,
                },
                None,
                Some(1),
            ),
            Opponent::Deck(list) => (deck(list), Some(list.clone()), None),
        };
        let record = Record {
            format: FORMAT.into(),
            version: VERSION,
            viewpoint: Viewer::All,
            source: Source::Solver,
            players: [
                PlayerInfo {
                    decklist: Some(decklist.clone()),
                },
                PlayerInfo { decklist: their_list },
            ],
            start: Start {
                players: [
                    StartPlayer {
                        deck: deck(&decklist),
                    },
                    StartPlayer { deck: theirs },
                ],
            },
            nodes: Vec::new(),
        };
        Session::at(cards, record, None, passive, seed).expect("a new record folds")
    }

    /// A new game from a decklist (player 0) against the passive opponent, with a record
    /// from player 0's view: their draws are chances from what they knew, and their prizes
    /// are dealt face down (setup odds are node 0 of a new record).
    pub fn new_game_from_your_view(cards: &'c Cards, decklist: Contents, seed: u64) -> Session<'c> {
        let mut record = Session::new_game(cards, decklist, Opponent::Passive, seed).record;
        record.viewpoint = Viewer::Player(0);
        record.nodes.clear();
        Session::at(cards, record, None, Some(1), seed).expect("a new record folds")
    }

    /// A session at a node of a record (`None`: its start). New actions go after that node:
    /// at the end of the main line they extend it, anywhere else they start a branch.
    /// `passive` is the passive opponent, if the record has one.
    pub fn at(
        cards: &'c Cards,
        record: Record,
        node: Option<usize>,
        passive: Option<Player>,
        seed: u64,
    ) -> Result<Session<'c>, game::RecordError> {
        let state = game::fold(&record, node)?;
        let next_id = max_id(&record) + 1;
        let mut session = Session {
            cards,
            placeholder: Card::placeholder(),
            passive,
            record,
            at: node,
            state,
            queue: VecDeque::new(),
            building: None,
            waiting: None,
            pause: Pause::Ended,
            called: false,
            declined: [false; 2],
            declined_triggers: Vec::new(),
            prizes_unseen: false,
            next_id,
            steps: 0,
            rng: Rng::new(seed),
        };
        session.run();
        Ok(session)
    }

    /// From now on, Prize cards the record's viewer takes go to their hand without being
    /// looked at: unknown instances, never a chance. The solver's way of never counting prize
    /// cards toward a goal (`docs/solver.md`); a take already waiting is resolved so.
    pub fn take_prizes_unseen(&mut self) {
        self.prizes_unseen = true;
        if let Pause::Chance(Chance {
            kind: ChanceKind::TakePrizes { player, count },
            ..
        }) = self.pause
        {
            self.waiting = None;
            if let Err(e) = turn::take_prizes_unseen(self, player, count) {
                self.stop(e);
                return;
            }
            self.run();
        }
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// The passive opponent, if the game has one.
    pub fn passive(&self) -> Option<Player> {
        self.passive
    }

    pub fn pause(&self) -> &Pause {
        &self.pause
    }

    /// What's left of the action being played, as text: two sessions with the same state and
    /// the same `work_left` run the same steps from here (the waiting and queued steps, the
    /// action built so far by kind and whether it drew, the triggers declined).
    pub fn work_left(&self) -> String {
        let building = self.building.as_ref().map(|b| {
            let drew = b
                .action
                .changes
                .iter()
                .any(|c| matches!(c.kind, ChangeKind::Draw { .. }));
            (&b.action.kind, drew)
        });
        format!(
            "{:?}|{:?}|{building:?}|{:?}|{:?}",
            self.waiting, self.queue, self.declined, self.declined_triggers
        )
    }

    /// The Pokémon whose Ability is being used, while its action is being played (the history
    /// holds it only once it ends).
    pub fn ability_in_use(&self) -> Option<Id> {
        match self.building.as_ref()?.action.kind {
            ActionKind::UseAbility { pokemon, .. } => Some(pokemon),
            _ => None,
        }
    }

    /// The card effects still to run in the action being played: the one waiting for the
    /// pause's choice or chance, then the queued ones.
    pub fn effects_ahead(&self) -> impl Iterator<Item = &Effect> {
        self.waiting
            .iter()
            .chain(&self.queue)
            .filter_map(|step| match step {
                Step::Effect { effect, .. } | Step::SearchFound { effect, .. } => Some(effect),
                _ => None,
            })
    }

    /// The card data the session plays with.
    pub fn card_data(&self) -> &'c Cards {
        self.cards
    }

    /// The card data of an instance the viewer knows.
    pub fn card(&self, id: Id) -> Option<&Card> {
        match self.state.print_of(id)? {
            PLACEHOLDER => Some(&self.placeholder),
            print => self.cards.of_print(print),
        }
    }

    /// The commands the engine waits for, each with whether it's legal: generated from the
    /// state, then checked as `submit` checks them.
    pub fn legal_commands(&self) -> Vec<(Command, Result<(), Reason>)> {
        let Pause::Commands(player) = self.pause else {
            return Vec::new();
        };
        let candidates = if self.state.phase == Phase::Setup {
            setup::place_start_candidates(self, player)
        } else {
            turn::candidates(self, player)
        };
        candidates
            .into_iter()
            .map(|c| {
                let verdict = self.check(&c);
                (c, verdict)
            })
            .collect()
    }

    /// Whether the player's Active could use its attack at `position` but for the going-first
    /// turn 1 rule: the attack is on its top card, nothing stops it (Asleep, Paralyzed) and
    /// its attached Energy pays the cost. Whether the engine can run the attack's text doesn't
    /// matter (the Can attack goal part, `docs/solver.md`).
    pub fn attack_ready(&self, player: Player, position: u8) -> bool {
        turn::attack_ready(self, player, position)
    }

    /// Whether the timing rules let the Pokémon `onto` (its bottom card) evolve now, by any
    /// means (Rare Candy too): not on either player's first turn, not the turn it was put into
    /// play, not twice in a turn.
    pub fn can_evolve_now(&self, onto: Id) -> bool {
        turn::can_evolve_now(self, onto).is_ok()
    }

    /// Whether the player's attached Energy pays their Active's Retreat Cost now
    /// (`turn::retreat_cost_paid`), whatever else stops a retreat.
    pub fn retreat_cost_paid(&self, player: Player) -> bool {
        turn::retreat_cost_paid(self, player)
    }

    /// How many Energy the player's attached Energy is short of their Active's Retreat Cost
    /// (`turn::retreat_short`): 0 when it pays it; none with no Active.
    pub fn retreat_short(&self, player: Player) -> Option<u32> {
        turn::retreat_short(self, player)
    }

    /// A copy of the position with `card` taken from its owner's hand, discard pile or the
    /// Pokémon it is attached to and put at `to`, nothing else done (no trigger, no rule
    /// checked): what a card not in play yet does to a cost is asked of the engine on it
    /// (ADR 0010, "The engine is asked"). The copy is for queries only.
    pub fn with_card_put(&self, card: Id, to: Put) -> Session<'c> {
        let mut copy = self.clone();
        let Some(owner) = copy.state.cards.get(&card).map(|c| c.owner) else {
            return copy;
        };
        let me = &mut copy.state.players[owner as usize];
        me.hand.retain(|&id| id != card);
        me.discard.retain(|&id| id != card);
        for pk in me.active.iter_mut().chain(me.bench.iter_mut()) {
            pk.attached.retain(|&id| id != card);
        }
        fn pokemon(
            me: &mut crate::game::state::PlayerState,
            bottom: Id,
        ) -> Option<&mut crate::game::state::Pokemon> {
            me.active
                .iter_mut()
                .chain(me.bench.iter_mut())
                .find(|pk| pk.stack[0] == bottom)
        }
        match to {
            Put::Onto(bottom) => {
                if let Some(pk) = pokemon(me, bottom) {
                    pk.attached.push(card);
                }
            }
            Put::Evolved(bottom) => {
                if let Some(pk) = pokemon(me, bottom) {
                    pk.stack.push(card);
                }
            }
            Put::Benched => me.bench.push(crate::game::state::Pokemon {
                stack: vec![card],
                attached: Vec::new(),
                counters: 0,
                conditions: Default::default(),
                face_down: false,
            }),
            Put::Stadium => copy.state.stadium = vec![card],
            Put::Active => {
                if let Some(i) = me.bench.iter().position(|pk| pk.stack[0] == card)
                    && let Some(active) = me.active.take()
                {
                    let benched = std::mem::replace(&mut me.bench[i], active);
                    me.active = Some(benched);
                }
            }
        }
        copy
    }

    /// The lockouts from attacks in force on the player this turn (`lockout::lockouts`).
    pub fn lockouts(&self, player: Player) -> Lockouts {
        lockout::lockouts(self, player)
    }

    /// Runs a command, or rejects it with the reason (writing nothing).
    pub fn submit(&mut self, command: Command) -> Result<(), Reason> {
        profile!("engine: submit");
        self.check(&command)?;
        let Pause::Commands(player) = self.pause else {
            return Err(Reason::NotNow);
        };
        self.steps = 0;
        match command {
            Command::PlaceStart { active, bench } => {
                self.queue.push_back(Step::Place {
                    player,
                    active: active.expect("checked"),
                    bench,
                });
            }
            Command::PlayCard { card } => {
                let steps = effect::play_steps(self, player, card);
                self.queue.extend(steps);
            }
            Command::UseAbility { pokemon } => {
                let steps = effect::ability_steps(self, player, pokemon);
                self.queue.extend(steps);
            }
            Command::UseStadium => {
                let steps = effect::stadium_steps(self, player);
                self.queue.extend(steps);
            }
            command => self.queue.push_back(turn::step(player, command)),
        }
        self.run();
        Ok(())
    }

    fn check(&self, command: &Command) -> Result<(), Reason> {
        let Pause::Commands(player) = self.pause else {
            return Err(Reason::NotNow);
        };
        match (self.state.phase, command) {
            (Phase::Setup, Command::PlaceStart { active, bench }) => {
                setup::check_place_start(self, player, *active, bench)
            }
            (Phase::Play, Command::PlaceStart { .. }) | (Phase::Setup, _) | (Phase::Ended, _) => {
                Err(Reason::NotNow)
            }
            (Phase::Play, command) => turn::check(self, player, command),
        }
    }

    /// Answers the pending choice.
    pub fn answer(&mut self, picks: &[Pick]) -> Result<(), Reason> {
        profile!("engine: answer");
        let Pause::Choice(choice) = &self.pause else {
            return Err(Reason::NotNow);
        };
        // Each pick once, or as many times as the options list it (copies of a print).
        for pick in picks {
            let times = |list: &[Pick]| list.iter().filter(|p| *p == pick).count();
            if times(picks) > times(&choice.options) {
                return Err(Reason::NotAnOption);
            }
        }
        let n = picks.len() as u32;
        if n < choice.min {
            return Err(Reason::TooFew);
        }
        if n > choice.max {
            return Err(Reason::TooMany);
        }
        if !choice.allows(picks) {
            return Err(Reason::NotAnOption);
        }
        let step = self.waiting.take().expect("a choice has its step");
        self.resume(step, Input::Picks(picks.to_vec()));
        Ok(())
    }

    /// Names the pending chance's outcome. Only an outcome that's still possible can be
    /// called; the node gets the `called` mark.
    pub fn call(&mut self, outcome: Outcome) -> Result<(), Reason> {
        profile!("engine: call");
        let Pause::Chance(chance) = &self.pause else {
            return Err(Reason::NotNow);
        };
        match (&chance.kind, &outcome) {
            (ChanceKind::CoinFlip, Outcome::Coin(_)) => {}
            (
                ChanceKind::Cards { .. } | ChanceKind::Prizes { .. } | ChanceKind::TakePrizes { .. },
                Outcome::Cards(_),
            ) => {
                if chance.probability(&outcome) == 0.0 {
                    return Err(Reason::NotPossible);
                }
            }
            _ => return Err(Reason::NotPossible),
        }
        self.called = true;
        let step = self.waiting.take().expect("a chance has its step");
        self.resume(step, Input::Outcome(outcome));
        Ok(())
    }

    /// Resolves the pending chance at random (seeded).
    pub fn roll(&mut self) -> Result<(), Reason> {
        let Pause::Chance(chance) = &self.pause else {
            return Err(Reason::NotNow);
        };
        let outcome = chance.draw(&mut self.rng);
        let step = self.waiting.take().expect("a chance has its step");
        self.resume(step, Input::Outcome(outcome));
        Ok(())
    }

    /// Runs steps until the session has to wait (or stops).
    fn run(&mut self) {
        loop {
            if self.steps >= STEP_LIMIT {
                self.stop(EngineError::StepLimit);
                return;
            }
            let step = match self.queue.pop_front() {
                Some(step) => step,
                None => match setup::next(self).or_else(|| turn::next(self)) {
                    Some(step) => step,
                    None => {
                        self.pause = Pause::Ended;
                        return;
                    }
                },
            };
            self.steps += 1;
            match self.exec(step) {
                Ok(None) => {}
                Ok(Some(pause)) => {
                    self.pause = pause;
                    return;
                }
                Err(e) => {
                    self.stop(e);
                    return;
                }
            }
        }
    }

    fn stop(&mut self, error: EngineError) {
        self.queue.clear();
        self.waiting = None;
        // An action stopped partway is in no node: back to the state at the last one.
        if self.building.take().is_some() {
            self.state = game::fold(&self.record, self.at).expect("the record folded before");
        }
        self.pause = Pause::Stopped(error);
    }

    fn resume(&mut self, step: Step, input: Input) {
        let resumed = match step {
            Step::Retreat { .. }
            | Step::Promote { .. }
            | Step::ConfusionFlip { .. }
            | Step::CheckupFlip { .. }
            | Step::TakePrizes { .. } => turn::resume(self, step, input),
            Step::Effect { .. }
            | Step::SearchFound { .. }
            | Step::Stage2Onto { .. }
            | Step::AttachOnto { .. }
            | Step::DevolveTo { .. }
            | Step::DamageFlip { .. }
            | Step::PlayTool { .. } => effect::resume(self, step, input),
            Step::OrderTriggers { .. } | Step::Trigger { .. } => trigger::resume(self, step, input),
            step => setup::resume(self, step, input),
        };
        if let Err(e) = resumed {
            self.stop(e);
            return;
        }
        self.run();
    }

    fn exec(&mut self, step: Step) -> Result<Option<Pause>, EngineError> {
        match step {
            Step::StartTurn { .. }
            | Step::Main { .. }
            | Step::PlayBasic { .. }
            | Step::AttachEnergy { .. }
            | Step::Evolve { .. }
            | Step::Retreat { .. }
            | Step::PayRetreat { .. }
            | Step::Attack { .. }
            | Step::Resolve { .. }
            | Step::EndTurn { .. }
            | Step::Checkup { .. }
            | Step::CheckupCounters { .. }
            | Step::CheckupFlip { .. }
            | Step::Recover { .. }
            | Step::KnockOuts
            | Step::TakePrizes { .. }
            | Step::WinCheck { .. }
            | Step::Promote { .. }
            | Step::NoPokemon { .. } => turn::exec(self, step),
            Step::PlayTrainer { .. }
            | Step::PlayStadium { .. }
            | Step::PlayTool { .. }
            | Step::UseAbility { .. }
            | Step::UseStadium { .. }
            | Step::Effect { .. }
            | Step::SearchFound { .. }
            | Step::Stage2Onto { .. }
            | Step::AttachOnto { .. }
            | Step::DevolveTo { .. }
            | Step::DamageFlip { .. }
            | Step::TrainerDone { .. } => effect::exec(self, step),
            Step::OrderTriggers { .. } | Step::Trigger { .. } | Step::TriggerCard { .. } => {
                trigger::exec(self, step)
            }
            step => setup::exec(self, step),
        }
    }

    /// Pauses `step` until the driver answers.
    fn wait(&mut self, step: Step, pause: Pause) -> Result<Option<Pause>, EngineError> {
        self.waiting = Some(step);
        Ok(Some(pause))
    }

    fn new_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// What the player knew of their own deck now, the action being built included, with
    /// their prizes' weights: `None` unless the record is from their view and knows their
    /// decklist.
    fn own_deck_now(&self, player: Player) -> Result<Option<(OwnDeck, PrizeWeights)>, EngineError> {
        if self.record.viewpoint != Viewer::Player(player) {
            return Ok(None);
        }
        // Once they've looked at their deck, it's all on the table: no need to fold the record.
        if has_seen_deck(&self.state, player, self.state.turn) {
            return Ok(self.record.start.players[player as usize]
                .deck
                .contents
                .as_ref()
                .map(|decklist| {
                    (
                        after_deck_search(decklist, &self.state, &self.state, player),
                        PrizeWeights::default(),
                    )
                }));
        }
        let mut record = self.record.clone();
        let node = match &self.building {
            Some(Building { action }) => {
                let index = self.node_index();
                record.nodes.push(Node {
                    parent: self.parent_for(index),
                    label: None,
                    called: false,
                    action: Arc::new(action.clone()),
                });
                Some(index)
            }
            None => self.at,
        };
        own_deck_with_weights(&record, node, player).map_err(record_error)
    }

    /// The chance of `count` cards from the pool of the player's deck when the session
    /// doesn't know its contents but knows their decklist (a record from their view): over
    /// only the cards drawn, from what they knew (`docs/engine.md`, "Draws from an unknown
    /// deck"). `None` for a deck whose decklist the session doesn't know.
    fn unknown_draw(&self, player: Player, count: u32) -> Result<Option<Chance>, EngineError> {
        self.chance_as_they_knew(player, ChanceKind::Cards { player, count })
    }

    /// A chance over the player's deck and unknown prizes from what they knew (`unknown_draw`),
    /// of this kind: a draw, or taking prizes they know only by inference.
    pub(super) fn chance_as_they_knew(
        &self,
        player: Player,
        kind: ChanceKind,
    ) -> Result<Option<Chance>, EngineError> {
        let Some((own, weights)) = self.own_deck_now(player)? else {
            return Ok(None);
        };
        // With nothing Not seen yet, the cards known in the deck pool are the pool, each copy
        // equally likely. From the first search that includes the prizes the record doesn't
        // name: they count as in the deck (each unseen copy 1/(D + k)); deck-out still goes
        // by the real deck count.
        let chance = if own.not_seen_yet.is_empty() {
            Chance {
                kind,
                pool: own.known_in_deck,
                unknown: None,
            }
        } else {
            let mut pool = own.known_in_deck.clone();
            for (print, n) in &own.not_seen_yet {
                match pool.iter_mut().find(|(p, _)| p == print) {
                    Some(entry) => entry.1 += n,
                    None => pool.push((print.clone(), *n)),
                }
            }
            Chance {
                kind,
                pool,
                unknown: Some(UnknownDeck {
                    prizes: own.split_prizes,
                    weights,
                }),
            }
        };
        Ok(Some(chance))
    }

    /// A new node's parent: `None` for the default, the previous node.
    fn parent_for(&self, index: usize) -> Option<Option<usize>> {
        if self.at == index.checked_sub(1) {
            None
        } else {
            Some(self.at)
        }
    }

    /// The index the next node gets.
    fn node_index(&self) -> usize {
        self.record.nodes.len()
    }

    fn begin(&mut self, kind: ActionKind) -> Result<(), EngineError> {
        let action = Action {
            kind,
            changes: Vec::new(),
            note: Note::default(),
        };
        let index = self.node_index();
        begin_action(&mut self.state, index, &action).map_err(record_error)?;
        self.building = Some(Building { action });
        Ok(())
    }

    fn change(&mut self, kind: ChangeKind) -> Result<(), EngineError> {
        let change = Change {
            kind,
            note: Note::default(),
        };
        let face_down = face_down_now(&self.state);
        apply_change(&mut self.state, &change, face_down).map_err(EngineError::Record)?;
        self.building
            .as_mut()
            .expect("changes go into an action")
            .action
            .changes
            .push(change);
        Ok(())
    }

    /// "recovers from all Special Conditions" (Festival Grounds): each Pokémon in play with a
    /// Special Condition that a restriction now protects loses them all, in the action that
    /// made the restriction apply (the Stadium played, an Energy attached).
    fn recover(&mut self) -> Result<(), EngineError> {
        let mut changes = Vec::new();
        for me in &self.state.players {
            for pk in me.active.iter().chain(&me.bench) {
                let c = pk.conditions;
                let any = c.rotation.is_some() || c.poisoned || c.burned;
                if !any || !continuous::protected_from_conditions(self, pk.stack[0]) {
                    continue;
                }
                let kinds = c
                    .rotation
                    .into_iter()
                    .chain(c.poisoned.then_some(ConditionKind::Poisoned))
                    .chain(c.burned.then_some(ConditionKind::Burned));
                for remove in kinds {
                    changes.push(ChangeKind::Condition {
                        pokemon: pk.stack[0],
                        add: None,
                        remove: Some(remove),
                    });
                }
            }
        }
        for change in changes {
            self.change(change)?;
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), EngineError> {
        self.recover()?;
        let Building { action } = self.building.take().expect("an action to finish");
        let action = Arc::new(action);
        let index = self.node_index();
        finish_action(&mut self.state, index, &action).map_err(record_error)?;
        // The default parent is the previous node (or the start, for the first node).
        let parent = self.parent_for(index);
        self.record.nodes.push(Node {
            parent,
            label: None,
            called: std::mem::take(&mut self.called),
            action,
        });
        self.at = Some(index);
        Ok(())
    }
}

/// What the driver gave a paused step.
#[derive(Debug)]
enum Input {
    Picks(Vec<Pick>),
    Outcome(Outcome),
}

fn record_error(e: game::RecordError) -> EngineError {
    EngineError::Record(e.to_string())
}

/// Whether the prints can all come from the pool (as a multiset).
fn within(prints: &[Print], pool: &Contents) -> bool {
    let mut left = pool.clone();
    prints
        .iter()
        .all(|p| match left.iter_mut().find(|(q, n)| q == p && *n > 0) {
            Some(entry) => {
                entry.1 -= 1;
                true
            }
            None => false,
        })
}

/// The largest instance ID any node of the record creates (0 if none).
fn max_id(record: &Record) -> Id {
    record
        .nodes
        .iter()
        .flat_map(|n| &n.action.changes)
        .flat_map(|c| match &c.kind {
            ChangeKind::Draw { cards, .. } | ChangeKind::FromDeck { cards, .. } => cards.as_slice(),
            _ => &[],
        })
        .map(|c| c.id)
        .max()
        .unwrap_or(0)
}
