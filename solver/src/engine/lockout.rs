//! Lockouts (`docs/engine.md`, "Lockouts"): lasting "can't" effects of attacks, read from the
//! history. An attack's script states each as a step that does nothing as it runs; the
//! Lockouts query finds last turn's attacks (yours from your previous turn, your opponent's
//! from theirs), reads their card files, and keeps each lockout whose boundary still holds.

use crate::cards;
use crate::game::action::ActionKind;
use crate::game::queries::{stack_before, stayed_active_since};
use crate::game::{Id, Player};
use crate::profile::profile;

use super::{Effect, Session};

/// A lasting "can't" effect of an attack, as a card file states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lockout {
    /// "During your next turn, this Pokémon can't use <attack>." Ends when the Pokémon moves
    /// to the Bench, evolves or devolves.
    ThisPokemonCantUse(&'static str),
    /// "During your next turn, this Pokémon can't attack." Ends as above.
    ThisPokemonCantAttack,
    /// "During your opponent's next turn, the Defending Pokémon can't attack." Ends as above.
    DefendingCantAttack,
    /// "During your opponent's next turn, the Defending Pokémon can't retreat." Ends as above.
    DefendingCantRetreat,
    /// "During your opponent's next turn, they can't play any Item cards from their hand."
    OpponentCantPlayItems,
}

/// What a lockout in force stops a Pokémon from doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Locked {
    /// Using the attack with this name.
    Attack(&'static str),
    /// Attacking at all.
    AnyAttack,
    Retreat,
}

/// The lockouts in force on a player this turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lockouts {
    /// Each Pokémon (by its bottom card) and what it can't do.
    pub pokemon: Vec<(Id, Locked)>,
    /// The player can't play Item cards from their hand.
    pub items: bool,
}

impl Lockouts {
    /// Whether the Pokémon (by its bottom card) can't use the attack with this name.
    pub fn attack_locked(&self, bottom: Id, name: &str) -> bool {
        self.pokemon.iter().any(|&(id, locked)| {
            id == bottom
                && match locked {
                    Locked::Attack(n) => n == name,
                    Locked::AnyAttack => true,
                    Locked::Retreat => false,
                }
        })
    }

    /// Whether the Pokémon (by its bottom card) can't retreat.
    pub fn retreat_locked(&self, bottom: Id) -> bool {
        self.pokemon.contains(&(bottom, Locked::Retreat))
    }
}

/// The Lockouts query: the lockouts in force on `player` now, from the attack of their own
/// previous turn (global turn two back) and their opponent's last turn (one back). Only an
/// attack whose card file states the lockout as a step it always runs counts (not under a
/// condition or a coin flip). Empty for the player whose turn it isn't.
pub fn lockouts(s: &Session, player: Player) -> Lockouts {
    profile!("engine: lockouts");
    let state = &s.state;
    let mut out = Lockouts::default();
    let back = |n: u32| state.turn.checked_sub(n);
    for (index, step) in state.history.iter().enumerate().rev() {
        if Some(step.turn) < back(2) {
            break;
        }
        let ActionKind::Attack {
            player: by,
            pokemon,
            attack,
            from,
        } = step.action.kind
        else {
            continue;
        };
        let own = by == player && Some(step.turn) == back(2);
        let theirs = by != player && Some(step.turn) == back(1);
        if !own && !theirs {
            continue;
        }
        let source = match from {
            Some(tool) => tool,
            None => match stack_before(state, pokemon, index).last() {
                Some(&top) => top,
                None => continue,
            },
        };
        let Some(script) = s
            .card(source)
            .and_then(|card| cards::attack_script(card, attack as usize))
        else {
            continue;
        };
        for effect in &script.steps {
            let Effect::Lockout(lockout) = effect else {
                continue;
            };
            // The Defending Pokémon, unless a prevention of attacks' effects (Mist Energy)
            // protected it as the attack was used (an effect from before stays).
            let defending = || {
                state.players[player as usize]
                    .active
                    .as_ref()
                    .map(|pk| pk.stack[0])
                    .filter(|&bottom| stayed_active_since(state, bottom, index))
                    .filter(|&bottom| !effects_prevented_then(s, index, player, bottom))
            };
            match (*lockout, own) {
                (Lockout::ThisPokemonCantUse(name), true) => {
                    if stayed_active_since(state, pokemon, index) {
                        out.pokemon.push((pokemon, Locked::Attack(name)));
                    }
                }
                (Lockout::ThisPokemonCantAttack, true) => {
                    if stayed_active_since(state, pokemon, index) {
                        out.pokemon.push((pokemon, Locked::AnyAttack));
                    }
                }
                (Lockout::DefendingCantAttack, false) => {
                    out.pokemon.extend(defending().map(|b| (b, Locked::AnyAttack)));
                }
                (Lockout::DefendingCantRetreat, false) => {
                    out.pokemon.extend(defending().map(|b| (b, Locked::Retreat)));
                }
                (Lockout::OpponentCantPlayItems, false) => out.items = true,
                _ => {}
            }
        }
    }
    out.pokemon.sort_unstable();
    out.pokemon.dedup();
    out
}

/// Whether the effects of the opponent's attacks on the Pokémon `bottom` (owned by `player`)
/// were prevented just before the history's action at `index` (`continuous::
/// attack_effects_prevented` on the board then, folded again from the start). Only when some
/// card in the game can prevent them, so the fold is rare.
fn effects_prevented_then(s: &Session, index: usize, player: Player, bottom: Id) -> bool {
    use super::continuous::{ContinuousKind, ModifierKind, Prevented};
    let can_prevent = s.state.cards.values().any(|info| {
        info.card
            .as_deref()
            .and_then(|print| s.cards.of_print(print))
            .and_then(|card| cards::of(&card.id))
            .is_some_and(|def| {
                def.continuous.iter().any(|e| {
                    e.kind == ContinuousKind::Modifier(ModifierKind::Prevent(Prevented::AttackEffects))
                })
            })
    });
    if !can_prevent {
        return false;
    }
    let mut then = crate::game::state::State::new_game(&s.record.start);
    for step in &s.state.history[..index] {
        if crate::game::fold::apply_action(&mut then, step.node, &step.action).is_err() {
            return false;
        }
    }
    let mut past = s.clone();
    past.state = then;
    super::continuous::attack_effects_prevented(&past, player, bottom)
}
