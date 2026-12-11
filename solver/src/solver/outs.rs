//! The goal's outs (M6 22, `docs/solver.md`, "Outs and goal-aware chance steps"): worked out
//! from the decklist's card files, never listed by the player, and shown on every result so
//! the player can spot a missing or unsupported one.
//!
//! A card of the decklist with a copy still in the deck (as the player knew it) is an out when
//! it is:
//! - a card the goal names;
//! - a **search** whose filter can find, still in the deck, a goal card or another out (into
//!   the hand, or into play for a goal that reads more than the hand): Poké Pad for a Pokémon
//!   without a Rule Box the goal names, Meowth ex while a Supporter it can find is an out;
//! - a **recovery** whose filter can find a goal card or an out in the discard pile;
//! - a **draw**;
//! - a **requirement** (ADR 0005): a card that meets an out's unmet requirement of a kind or
//!   name.
//!
//! Only cards the player could use this turn with the card drawn: an Item's effect, a
//! Supporter's while the turn's Supporter isn't played, a Pokémon's Ability (benched from the
//! hand, it can use it), a Special Energy's attach trigger (attached from the hand). Searches
//! that find outs make it a least fixpoint: a card is an out only through cards already outs,
//! so a search never makes itself one by finding its own copies. **Requirements**: what an out's costs and conditions read by kind or name (the
//! Basic Fighting Energy Lunar Cycle discards, Solrock in play for it), less the other outs
//! and the names already in play; and so is what an Ability of a Pokémon in play still to use
//! this turn requires, when it can bring a goal card or an out (the Lunatone on the Bench
//! drawing after Lillie's Determination). Read from the scripts by DSL word (`requires`),
//! never by card name. A cost that reads only a count (Ultra Ball's two discards) makes no
//! card an out.
//!
//! A card listed as an out that can't help in some line only costs ticket 23 speed, never
//! exactness: classes kept apart are always exact.
//!
//! **A second copy of an Ability isn't an out** (M6 33, `SpeedUps::ability_copies`; the result
//! always): a Pokémon isn't an out by an activated Ability limited to one a turn by name ("You
//! can't use more than 1 Lunar Cycle Ability each turn") while a Pokémon of the player's in
//! play has that Ability and nothing can take it out of play or evolve it this turn. Whatever
//! the copy drawn could do with it, the one in play can (the same conditions, read in play),
//! and once one has used it neither can again. Outs only decide classes and keys, so leaving
//! it out is exact; it is then a harmless card for "Thin before the shuffle" (`thin.rs`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect, Script, Status};
use crate::engine::{Condition, Effect};
use crate::game::action::Zone;
use crate::game::queries::{abilities_used_this_turn, supporter_played_this_turn};
use crate::game::record::Contents;
use crate::game::{self, Id, Player, Print, Record, State, Viewer};
use crate::profile::profile;

use super::facts::{self, EffectFacts};
use super::pieces::Needs;
use super::{Goal, Search, SolveError};
use crate::engine::Session;

/// The goal's outs at a node.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outs {
    /// By kind, then in the decklist's order; on a result (`outs`, ticket M6a 17), those in the
    /// deck, then the hand's, then the Abilities in play.
    pub outs: Vec<Out>,
}

impl Outs {
    /// What kind of out the print is, if it is one.
    pub fn kind_of(&self, print: &str) -> Option<OutKind> {
        self.outs.iter().find(|o| o.print == print).map(|o| o.kind)
    }
}

/// A card of the decklist that, drawn, can get the player to the goal this turn, or that an
/// out not spent still requires; on a result, also one in the hand, or an Ability in play.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Out {
    /// The card; for an Ability in play, the Pokémon's top card.
    pub print: Print,
    pub kind: OutKind,
    /// Whether the engine runs the card's effects (`cards::status`); an unsupported out is
    /// treated as blank.
    pub supported: bool,
    /// Where it is.
    pub place: OutPlace,
    /// For an Ability in play, its name ("Lunar Cycle").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ability: Option<String>,
}

/// Where an out is (ticket M6a 17).
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutPlace {
    /// In the deck as the player knew it.
    Deck,
    Hand,
    /// An Ability of a Pokémon in play, not yet used this turn.
    Play,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutKind {
    /// A card the goal names.
    Named,
    /// Searches the deck for a goal card.
    Search,
    /// Takes a goal card back from the discard pile.
    Recovery,
    /// Draws.
    Draw,
    /// Meets an unmet requirement of an out not spent, of a kind or name (the Basic Fighting
    /// Energy Lunar Cycle discards, Solrock in play for it).
    Requirement,
}

/// The goal's outs at `node` of `record` (`None`: its start), from what the turn player knew
/// there.
pub fn outs(cards: &Cards, record: &Record, node: Option<usize>, goal: &Goal) -> Result<Outs, SolveError> {
    let state = game::fold(record, node).map_err(SolveError::Record)?;
    let player = state.turn_player().ok_or(SolveError::NotATurn)?;
    let seen = match record.viewpoint {
        Viewer::Player(viewer) if viewer == player => record.clone(),
        Viewer::Player(_) => return Err(SolveError::NotYourTurn),
        Viewer::All => game::project(record, player).map_err(SolveError::Record)?,
    };
    let known = game::as_they_knew_it(&seen, node, player).map_err(SolveError::Record)?;
    let state = game::fold(&known, node).map_err(SolveError::Record)?;
    let decklist = known.start.players[player as usize].deck.contents.clone();
    Ok(listed_outs(
        cards,
        &Needs::of(goal),
        &state,
        player,
        decklist.as_ref(),
        true,
    ))
}

impl Search<'_> {
    /// The goal's outs at the search's start, as the result lists them (`listed_outs`).
    pub(super) fn outs(&self, s: &Session) -> Outs {
        let decklist = s.record().start.players[self.player as usize]
            .deck
            .contents
            .as_ref();
        listed_outs(
            self.cards,
            &self.needs,
            s.state(),
            self.player,
            decklist,
            self.speed_ups.ability_copies,
        )
    }
}

impl Search<'_> {
    /// What the outs not spent require at the session's position (`required`).
    pub(super) fn required(&self, s: &Session) -> Required<'_> {
        let decklist = s.record().start.players[self.player as usize]
            .deck
            .contents
            .as_ref();
        required(
            self.cards,
            &self.needs,
            s.state(),
            self.player,
            decklist,
            self.speed_ups.ability_copies,
            s.ability_in_use(),
        )
    }
}

/// The goal's outs in `state` for `player`, whose decklist is `decklist` (none known: none);
/// with `ability_copies`, a second copy of an Ability isn't an out.
pub(super) fn outs_at(
    cards: &Cards,
    needs: &Needs,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
) -> Outs {
    outs_and_kinds(cards, needs, state, player, decklist, ability_copies).0
}

/// As `outs_at`, with what kind of out each print of the decklist would be wherever its
/// copies are (an out in the hand with no copy left in the deck included).
pub(super) fn outs_and_kinds(
    cards: &Cards,
    needs: &Needs,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
) -> (Outs, Vec<(Print, OutKind)>) {
    profile!("outs: outs_and_kinds");
    let Some(list) = decklist else {
        return (Outs::default(), Vec::new());
    };
    let me = &state.players[player as usize];
    // The copies of each print out of the deck: in the hand, the discard pile, the Lost Zone,
    // the prizes and in play.
    let gone = {
        profile!("outs: in_deck counts");
        let mut gone: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let in_play = me
            .active
            .iter()
            .chain(&me.bench)
            .flat_map(|pk| pk.stack.iter().chain(&pk.attached));
        for &id in me
            .hand
            .iter()
            .chain(&me.discard)
            .chain(&me.lost_zone)
            .chain(&me.prizes)
            .chain(in_play)
        {
            if let Some(print) = state.print_of(id) {
                *gone.entry(print).or_default() += 1;
            }
        }
        gone
    };
    let in_deck = |print: &str, copies: u32| copies as usize > gone.get(print).copied().unwrap_or(0);
    let all: Vec<(&Print, &Card, bool)> = {
        profile!("outs: decklist read");
        list.iter()
            .filter_map(|(print, copies)| Some((print, cards.of_print(print)?, in_deck(print, *copies))))
            .collect()
    };
    let to_play = !needs.only_the_hand();
    let supporter_played = {
        profile!("outs: supporter_spent_or_playing");
        super::inert::supporter_spent_or_playing(state, cards, player)
    };
    let given = if ability_copies {
        given_in_play(cards, state, player, list)
    } else {
        Vec::new()
    };
    let scripts: Vec<Option<&Script>> = all
        .iter()
        .map(|(_, card, _)| usable_script(card, supporter_played, &given))
        .collect();

    // What kind of out each print of the decklist would be, wherever its copies are: the
    // least fixpoint from the goal's cards, a search or recovery becoming an out once it can
    // find a goal card or an out.
    let mut kinds: Vec<Option<OutKind>> = {
        profile!("outs: needs.out");
        all.iter()
            .map(|(print, card, _)| needs.out(print, card).then_some(OutKind::Named))
            .collect()
    };
    // The Abilities of the player's Pokémon in play still to use this turn that can bring a
    // goal card or an out (Lunar Cycle draws): what they require is an out too.
    let in_play_scripts: Vec<&Script> = loop {
        let in_deck: Vec<&Card> = all
            .iter()
            .zip(&kinds)
            .filter(|((_, _, in_deck), kind)| *in_deck && kind.is_some())
            .map(|((_, card, _), _)| *card)
            .collect();
        let in_discard: Vec<&Card> = me
            .discard
            .iter()
            .filter_map(|&id| {
                let print = state.print_of(id)?;
                let i = all.iter().position(|(p, _, _)| p.as_str() == print);
                let card = cards.of_print(print)?;
                (needs.out(print, card) || i.is_some_and(|i| kinds[i].is_some())).then_some(card)
            })
            .collect();
        let finds = Finds {
            in_deck: &in_deck,
            in_discard: &in_discard,
            to_play,
        };
        let mut changed = false;
        for (kind, script) in kinds.iter_mut().zip(&scripts) {
            if kind.is_none() {
                *kind = script.and_then(|s| finds.kind(s));
                changed |= kind.is_some();
            }
        }
        if !changed {
            break usable_in_play(cards, state, player)
                .into_iter()
                .filter(|script| finds.kind(script).is_some())
                .collect();
        }
    };

    let mut found: Vec<(Out, Option<&Script>)> = all
        .iter()
        .zip(kinds.iter().zip(&scripts))
        .filter(|((_, _, in_deck), _)| *in_deck)
        .filter_map(|((print, card, _), (kind, script))| {
            let out = Out {
                print: (*print).clone(),
                kind: (*kind)?,
                supported: supported(card),
                place: OutPlace::Deck,
                ability: None,
            };
            Some((out, *script))
        })
        .collect();
    found.sort_by_key(|(out, _)| out.kind);

    // A name already in play is never required.
    let in_play = names_in_play(cards, state, player);
    let mut required: Vec<Out> = Vec::new();
    let scripts = found
        .iter()
        .filter_map(|(_, script)| *script)
        .chain(in_play_scripts);
    // Whether each print of the decklist is an out already, at its first place in `all`.
    let first: Vec<usize> = all
        .iter()
        .enumerate()
        .map(|(i, (print, _, _))| all[..i].iter().position(|(p, _, _)| p == print).unwrap_or(i))
        .collect();
    let mut is_out: Vec<bool> = all
        .iter()
        .map(|(print, _, _)| found.iter().any(|(out, _)| out.print == **print))
        .collect();
    for script in scripts {
        let requirements = Requirements::of(script);
        for (i, (print, card, _)) in all.iter().enumerate() {
            if !is_out[first[i]] && requirements.require(card, &in_play) {
                is_out[first[i]] = true;
                required.push(Out {
                    print: (*print).clone(),
                    kind: OutKind::Requirement,
                    supported: supported(card),
                    place: OutPlace::Deck,
                    ability: None,
                });
            }
        }
    }
    let mut every: Vec<(Print, OutKind)> = all
        .iter()
        .zip(&kinds)
        .filter_map(|((print, _, _), kind)| Some(((*print).clone(), (*kind)?)))
        .collect();
    for out in &required {
        if !every.iter().any(|(print, _)| *print == out.print) {
            every.push((out.print.clone(), out.kind));
        }
    }
    let outs = Outs {
        outs: found.into_iter().map(|(out, _)| out).chain(required).collect(),
    };
    (outs, every)
}

/// Whether the engine runs the card's effects.
fn supported(card: &Card) -> bool {
    matches!(cards::status(card), Status::Supported(_))
}

/// The goal's outs as a result lists them (ticket M6a 17, `docs/solver.md`, "Outs", the page's
/// outs list): those in the deck (`outs_at`), then the outs in the hand, then the activated
/// Abilities of the player's Pokémon in play not yet used this turn that can bring a goal card
/// or an out. Spent outs are left off: a Supporter once the turn's is played, a Pokémon whose
/// Ability one in play already gives, a Basic with the Bench full, an Ability used (or its
/// name's); a requirement card only while an out not spent requires it, covered or not. A goal
/// card in the hand is listed too (owner, 2026-12-04).
pub(super) fn listed_outs(
    cards: &Cards,
    needs: &Needs,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
) -> Outs {
    let (mut outs, every) = outs_and_kinds(cards, needs, state, player, decklist, ability_copies);
    let Some(list) = decklist else {
        return outs;
    };
    let me = &state.players[player as usize];
    let supporter_played = {
        profile!("outs: supporter_spent_or_playing");
        super::inert::supporter_spent_or_playing(state, cards, player)
    };
    let given = if ability_copies {
        given_in_play(cards, state, player, list)
    } else {
        Vec::new()
    };
    let bench_full = me.bench.len() >= crate::game::queries::bench_limit(state, player);
    let in_play = names_in_play(cards, state, player);
    let kind_of = |print: &str| every.iter().find(|(p, _)| p == print).map(|(_, k)| *k);

    // The Abilities in play still to use that can bring a goal card or an out.
    let in_deck: Vec<&Card> = outs
        .outs
        .iter()
        .filter(|o| o.kind != OutKind::Requirement)
        .filter_map(|o| cards.of_print(&o.print))
        .collect();
    let in_discard: Vec<&Card> = me
        .discard
        .iter()
        .filter_map(|&id| {
            let print = state.print_of(id)?;
            kind_of(print)
                .is_some_and(|k| k != OutKind::Requirement)
                .then(|| cards.of_print(print))?
        })
        .collect();
    let finds = Finds {
        in_deck: &in_deck,
        in_discard: &in_discard,
        to_play: !needs.only_the_hand(),
    };
    let usable = usable_in_play(cards, state, player);
    let mut abilities: Vec<(Out, &Script)> = Vec::new();
    for pk in me.active.iter().chain(&me.bench) {
        let Some(card) = pk
            .stack
            .last()
            .and_then(|&id| cards.of_print(state.print_of(id)?))
        else {
            continue;
        };
        let Some(CardEffect::Pokemon(pokemon)) = cards::of(&card.id).map(|def| &def.effect) else {
            continue;
        };
        let Some(ability) = pokemon.ability.as_ref().filter(|a| a.trigger.is_none()) else {
            continue;
        };
        if !usable.iter().any(|u| std::ptr::eq(*u, &ability.script)) {
            continue;
        }
        let Some(kind) = finds.kind(&ability.script) else {
            continue;
        };
        abilities.push((
            Out {
                print: card.id.clone(),
                kind,
                supported: supported(card),
                place: OutPlace::Play,
                ability: card.abilities.first().map(|a| a.name.clone()),
            },
            &ability.script,
        ));
    }

    // The outs in the hand, each print once.
    let mut hand: Vec<(Out, Option<&Script>)> = Vec::new();
    for &id in &me.hand {
        let Some(print) = state.print_of(id) else {
            continue;
        };
        let Some(card) = cards.of_print(print) else {
            continue;
        };
        if hand.iter().any(|(o, _)| o.print == print) {
            continue;
        }
        let script = usable_script(card, supporter_played, &given);
        let usable = match kind_of(print) {
            None | Some(OutKind::Requirement) => false,
            Some(OutKind::Named) => true,
            Some(_) => script.is_some() && !(card.is_basic_pokemon() && bench_full),
        };
        if usable && let Some(kind) = kind_of(print) {
            hand.push((
                Out {
                    print: print.to_string(),
                    kind,
                    supported: supported(card),
                    place: OutPlace::Hand,
                    ability: None,
                },
                script,
            ));
        }
    }

    // Requirement cards in the hand, and those in the deck an out in the hand requires, of
    // the outs not spent: in the deck, in the hand and the Abilities in play.
    let deck_scripts: Vec<&Script> = outs
        .outs
        .iter()
        .filter(|o| o.kind != OutKind::Requirement)
        .filter_map(|o| usable_script(cards.of_print(&o.print)?, supporter_played, &given))
        .collect();
    let hand_scripts: Vec<&Script> = hand.iter().filter_map(|(_, s)| *s).collect();
    let required_by =
        |scripts: &[&'static Script], card: &Card| scripts.iter().any(|s| requires(s, card, &in_play));
    let ability_scripts: Vec<&Script> = abilities.iter().map(|(_, s)| *s).collect();
    let is_out = |print: &str, listed: &[(Out, Option<&Script>)]| {
        kind_of(print).is_some_and(|k| k != OutKind::Requirement)
            || listed.iter().any(|(o, _)| o.print == print)
    };
    let mut hand_requirements: Vec<Out> = Vec::new();
    for &id in &me.hand {
        let Some(print) = state.print_of(id) else {
            continue;
        };
        let Some(card) = cards.of_print(print) else {
            continue;
        };
        if is_out(print, &hand) || hand_requirements.iter().any(|o| o.print == print) {
            continue;
        }
        let required = required_by(&deck_scripts, card)
            || required_by(&hand_scripts, card)
            || required_by(&ability_scripts, card);
        if required {
            hand_requirements.push(Out {
                print: print.to_string(),
                kind: OutKind::Requirement,
                supported: supported(card),
                place: OutPlace::Hand,
                ability: None,
            });
        }
    }
    let deck_prints: Vec<&Print> = outs.outs.iter().map(|o| &o.print).collect();
    let mut deck_requirements: Vec<Out> = Vec::new();
    for (print, card) in list
        .iter()
        .filter(|(print, _)| !deck_prints.contains(&print))
        .filter_map(|(print, _)| Some((print, cards.of_print(print)?)))
    {
        let in_deck = all_in_deck(state, player, list, print);
        if in_deck && kind_of(print).is_none() && required_by(&hand_scripts, card) {
            deck_requirements.push(Out {
                print: print.clone(),
                kind: OutKind::Requirement,
                supported: supported(card),
                place: OutPlace::Deck,
                ability: None,
            });
        }
    }
    outs.outs.extend(deck_requirements);
    outs.outs.extend(hand.into_iter().map(|(o, _)| o));
    outs.outs.extend(hand_requirements);
    outs.outs.extend(abilities.into_iter().map(|(o, _)| o));
    outs
}

/// Whether a copy of the print is still in the deck as the player knew it.
fn all_in_deck(state: &State, player: Player, list: &Contents, print: &str) -> bool {
    let me = &state.players[player as usize];
    let count = |ids: &[Id]| {
        ids.iter()
            .filter(|&&id| state.print_of(id) == Some(print))
            .count()
    };
    let mut gone =
        count(&me.hand) + count(&me.discard) + count(&me.lost_zone) + count(&me.prizes) + count(&me.pending);
    for pk in me.active.iter().chain(&me.bench) {
        gone += count(&pk.stack) + count(&pk.attached);
    }
    let copies = list.iter().find(|(p, _)| p == print).map_or(0, |(_, n)| *n);
    copies as usize > gone
}

/// What the outs not spent still require, read from the position (ticket M6a 15,
/// `docs/solver.md`, "Outs", Spent): a card a discard filter passes or an effect reads in play
/// is tracked only while this says so.
pub(super) struct Required<'c> {
    /// The scripts of the outs not spent.
    scripts: Vec<&'static Script>,
    /// The names in play that meet a requirement for the rest of the turn: none while the
    /// decklist can take a Pokémon out of play.
    in_play: Vec<&'c str>,
}

impl Required<'_> {
    /// Whether an out not spent requires the card (`requires`).
    pub(super) fn card(&self, card: &Card) -> bool {
        self.scripts
            .iter()
            .any(|script| requires(script, card, &self.in_play))
    }

    /// Whether an out not spent requires a Pokémon of this name in play, while none is.
    pub(super) fn name_in_play(&self, card: &Card) -> bool {
        card.kind == Kind::Pokemon && self.card(card)
    }

    /// Whether an out not spent requires the card as a cost (a discard filter it passes), not
    /// only by its name in play.
    pub(super) fn as_cost(&self, card: &Card) -> bool {
        self.scripts
            .iter()
            .any(|script| Requirements::of(script).discards.iter().any(|f| f.passes(card)))
    }
}

/// What the outs not spent require in `state` (`Required`), with the Ability of `in_use`
/// being used (spent: its requirements are paid). An out here is a card of the
/// decklist that is one wherever its copies are, its searches finding any card of the decklist
/// that is a goal card or an out: a superset of the outs at the position, fixed for the turn,
/// so a card counted as one that can't help only keeps more apart. It is **spent** once no
/// copy is where it could still be used:
/// - in the deck as the player knew it, or the hand: while the player could use it (an Item; a
///   Supporter while the turn's Supporter isn't played or being played; a Pokémon's Ability
///   unless one in play gives it), and for a Basic Pokémon while the Bench has room;
/// - in the discard pile, while an effect of the decklist can take it back;
/// - being played (its effect still running);
/// - in play: an activated Ability not yet used this turn (nor its name's) and not being used,
///   and any copy while
///   the decklist can take a Pokémon out of play (it could come back to the deck).
///
/// Each of these only ends as the turn goes on: the turn's Supporter stays played, an Ability
/// stays used, a Pokémon in play only gives more, copies only leave these places (a card back
/// into the deck comes from the hand or, counted, from play), the Bench only fills while
/// nothing takes a Pokémon out of play, and a name in play stays there then. So `Required`
/// only shrinks, and a card once untracked stays untracked ("Why spent is exact").
pub(super) fn required<'c>(
    cards: &'c Cards,
    needs: &Needs,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
    in_use: Option<Id>,
) -> Required<'c> {
    let Some(list) = decklist else {
        return Required {
            scripts: Vec::new(),
            in_play: Vec::new(),
        };
    };
    let me = &state.players[player as usize];
    let all: Vec<(&Print, &Card, u32)> = list
        .iter()
        .filter_map(|(print, copies)| Some((print, cards.of_print(print)?, *copies)))
        .collect();
    let decklist_scripts: Vec<&Script> = all
        .iter()
        .filter_map(|(_, card, _)| cards::of(&card.id))
        .flat_map(|def| super::reach::scripts_of(&def.effect))
        .collect();
    let leaves_play = decklist_scripts.iter().any(|s| super::reach::takes_from_play(s));
    let recovers = |card: &Card| {
        decklist_scripts.iter().any(|script| {
            script
                .costs
                .iter()
                .chain(&script.steps)
                .any(|e| takes_back(e, card))
        })
    };

    // What kind of out each print is wherever its copies are, a search or recovery finding any
    // card of the decklist that is a goal card or an out.
    let to_play = !needs.only_the_hand();
    let any_use: Vec<Option<&Script>> = all
        .iter()
        .map(|(_, card, _)| usable_script(card, false, &[]))
        .collect();
    let mut kinds: Vec<Option<OutKind>> = {
        profile!("outs: needs.out");
        all.iter()
            .map(|(print, card, _)| needs.out(print, card).then_some(OutKind::Named))
            .collect()
    };
    let finds_of = |kinds: &[Option<OutKind>]| -> Vec<&Card> {
        all.iter()
            .zip(kinds)
            .filter(|(_, kind)| kind.is_some())
            .map(|((_, card, _), _)| *card)
            .collect()
    };
    loop {
        let found = finds_of(&kinds);
        let finds = Finds {
            in_deck: &found,
            in_discard: &found,
            to_play,
        };
        let mut changed = false;
        for (kind, script) in kinds.iter_mut().zip(&any_use) {
            if kind.is_none() {
                *kind = script.and_then(|s| finds.kind(s));
                changed |= kind.is_some();
            }
        }
        if !changed {
            break;
        }
    }
    let found = finds_of(&kinds);
    let finds = Finds {
        in_deck: &found,
        in_discard: &found,
        to_play,
    };

    let count = |ids: &[Id], print: &str| {
        ids.iter()
            .filter(|&&id| state.print_of(id) == Some(print))
            .count()
    };
    let in_play_count = |print: &str| {
        me.active
            .iter()
            .chain(&me.bench)
            .map(|pk| count(&pk.stack, print) + count(&pk.attached, print))
            .sum::<usize>()
    };
    let supporter_spent = super::inert::supporter_spent_or_playing(state, cards, player);
    let given = if ability_copies {
        given_in_play(cards, state, player, list)
    } else {
        Vec::new()
    };
    let bench_full = me.bench.len() >= crate::game::queries::bench_limit(state, player);
    let mut scripts: Vec<&'static Script> = Vec::new();
    for ((print, card, copies), kind) in all.iter().zip(&kinds) {
        if !kind.is_some_and(|k| k != OutKind::Requirement) {
            continue;
        }
        let Some(script) = usable_script(card, supporter_spent, &given) else {
            continue;
        };
        let gone = count(&me.discard, print)
            + count(&me.lost_zone, print)
            + count(&me.prizes, print)
            + count(&me.hand, print)
            + in_play_count(print)
            + count(&me.pending, print);
        let benchable = !card.is_basic_pokemon() || !bench_full || leaves_play;
        let in_deck_or_hand = (*copies as usize > gone || count(&me.hand, print) > 0) && benchable;
        let in_discard = count(&me.discard, print) > 0 && recovers(card) && benchable;
        let in_play = leaves_play && in_play_count(print) > 0;
        if in_deck_or_hand || in_discard || in_play {
            scripts.push(script);
        }
    }
    for (script, _) in usable_in_play_named(cards, state, player, in_use) {
        if finds.kind(script).is_some() {
            scripts.push(script);
        }
    }
    for &id in &me.pending {
        let effect = state
            .print_of(id)
            .and_then(|print| cards.of_print(print))
            .and_then(|card| cards::of(&card.id))
            .map(|def| &def.effect);
        if let Some(CardEffect::Item(script) | CardEffect::Supporter(script)) = effect {
            scripts.push(script);
        }
    }
    Required {
        scripts,
        in_play: if leaves_play {
            Vec::new()
        } else {
            names_in_play(cards, state, player)
        },
    }
}

/// The names the ways not spent in play or in the hand require in play while no Pokémon of
/// that name is (#122, `docs/solver.md`, "Outs"): each with the filters of that way's discards,
/// its cost. A way in play is an activated Ability not used this turn (nor its name's); one in
/// the hand a card the player could still use (`usable_script`). Read by DSL word
/// (`Requirements`), never by card name.
pub(super) fn named_requirements(
    cards: &Cards,
    state: &State,
    player: Player,
    list: &Contents,
) -> Vec<(&'static str, Vec<&'static crate::engine::Filter>)> {
    profile!("outs: named_requirements");
    let me = &state.players[player as usize];
    let supporter_spent = super::inert::supporter_spent_or_playing(state, cards, player);
    let given = given_in_play(cards, state, player, list);
    let in_hand = me
        .hand
        .iter()
        .filter_map(|&id| cards.of_print(state.print_of(id)?))
        .filter_map(|card| usable_script(card, supporter_spent, &given));
    let in_play = names_in_play(cards, state, player);
    let mut found: Vec<(&'static str, Vec<&'static crate::engine::Filter>)> = Vec::new();
    for script in usable_in_play(cards, state, player).into_iter().chain(in_hand) {
        let requirements = Requirements::of(script);
        for &name in &requirements.named {
            if !in_play.contains(&name) {
                found.push((name, requirements.discards.clone()));
            }
        }
    }
    found
}

/// Whether the effect can take the card back from the discard pile.
fn takes_back(effect: &Effect, card: &Card) -> bool {
    effect
        .walk()
        .any(|f| f.from_discard.is_some_and(|filter| filter.passes(card)))
}

/// The names of the player's Pokémon in play.
fn names_in_play<'c>(cards: &'c Cards, state: &State, player: Player) -> Vec<&'c str> {
    profile!("outs: names_in_play");
    let me = &state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter_map(|pk| cards.of_print(state.print_of(*pk.stack.last()?)?))
        .map(|card| card.name.as_str())
        .collect()
}

/// Whether the hand already covers a requirement card (`print`, `card`) for every use the turn
/// has left (rule 5's thin, ticket M6a 12): no other out still in the deck requires it, and the hand
/// has at least as many copies as the uses left this turn that need it: each activated Ability
/// in play not yet used, and each of `more` (Abilities the line could still bring into play),
/// an Ability limited by name counted once.
#[allow(clippy::too_many_arguments)]
pub(super) fn hand_covers(
    cards: &Cards,
    state: &State,
    player: Player,
    decklist: Option<&Contents>,
    ability_copies: bool,
    outs: &Outs,
    (print, card): (&str, &Card),
    more: &[(&'static Script, Option<&'static str>)],
) -> bool {
    let in_play = names_in_play(cards, state, player);
    let supporter_played = supporter_played_this_turn(state, cards, player);
    let given = match decklist {
        Some(list) if ability_copies => given_in_play(cards, state, player, list),
        _ => Vec::new(),
    };
    let required_by_an_out = outs
        .outs
        .iter()
        .filter(|o| o.kind != OutKind::Requirement)
        .filter_map(|o| usable_script(cards.of_print(&o.print)?, supporter_played, &given))
        .any(|script| requires(script, card, &in_play));
    if required_by_an_out {
        return false;
    }
    let mut named: Vec<&str> = Vec::new();
    let mut uses = 0;
    for &(script, name) in usable_in_play_named(cards, state, player, None)
        .iter()
        .chain(more)
    {
        if !requires(script, card, &in_play) {
            continue;
        }
        match name {
            Some(name) if named.contains(&name) => {}
            Some(name) => {
                named.push(name);
                uses += 1;
            }
            None => uses += 1,
        }
    }
    let me = &state.players[player as usize];
    let held = me
        .hand
        .iter()
        .filter(|&&id| state.print_of(id) == Some(print))
        .count();
    held >= uses
}

/// The script the player could use with the card drawn: an Item's, a Supporter's while the
/// turn's Supporter isn't played, a Pokémon's Ability unless a Pokémon in play gives it
/// (`given`, by its one-a-turn name), a Special Energy's attach trigger (Enriching Energy's
/// draw, a draw out; Telepathic Psychic Energy's search, a search out). The attach trigger is
/// listed even once the turn's attachment is used, or when no Pokémon its `onto` needs is in
/// play: an out that can't help only costs speed.
pub(super) fn usable_script(card: &Card, supporter_played: bool, given: &[&str]) -> Option<&'static Script> {
    profile!("outs: usable_script");
    match &cards::of(&card.id)?.effect {
        CardEffect::Item(script) => Some(script),
        CardEffect::Supporter(script) => (!supporter_played).then_some(script),
        CardEffect::Pokemon(pokemon) => pokemon
            .ability
            .as_ref()
            .filter(|a| !a.one_per_turn_named.is_some_and(|n| given.contains(&n)))
            .map(|a| &a.script),
        CardEffect::Energy(e) => e.on_attach.as_ref().map(|t| &t.script),
        CardEffect::Tool | CardEffect::Stadium => None,
    }
}

/// The one-a-turn names of activated Abilities a Pokémon of the player's in play gives for
/// the rest of the turn: nothing in the decklist evolves it, and its own effects can't take
/// it out of play.
pub(super) fn given_in_play(
    cards: &Cards,
    state: &State,
    player: Player,
    list: &Contents,
) -> Vec<&'static str> {
    profile!("outs: given_in_play");
    let me = &state.players[player as usize];
    let evolves = |name: &str| {
        list.iter()
            .filter_map(|(print, _)| cards.of_print(print))
            .any(|c| c.evolves_from.as_deref() == Some(name))
    };
    let mut given = Vec::new();
    for pk in me.active.iter().chain(&me.bench) {
        let Some(card) = pk
            .stack
            .last()
            .and_then(|&id| cards.of_print(state.print_of(id)?))
        else {
            continue;
        };
        let Some(CardEffect::Pokemon(pokemon)) = cards::of(&card.id).map(|def| &def.effect) else {
            continue;
        };
        let leaves = super::reach::scripts_of(&cards::of(&card.id).unwrap().effect)
            .iter()
            .any(|s| super::reach::takes_from_play(s));
        if let Some(ability) = &pokemon.ability
            && ability.trigger.is_none()
            && let Some(name) = ability.one_per_turn_named
            && !leaves
            && !evolves(&card.name)
        {
            given.push(name);
        }
    }
    given
}

/// The goal cards searches and recoveries could find.
struct Finds<'a> {
    in_deck: &'a [&'a Card],
    in_discard: &'a [&'a Card],
    /// The goal reads more than the hand: a search into play counts too.
    to_play: bool,
}

impl Finds<'_> {
    /// What kind of out a script makes, if any (the first kind when it is several).
    fn kind(&self, script: &'static Script) -> Option<OutKind> {
        profile!("outs: Finds::kind");
        // Each effect's first kind in its walk, the least of them.
        let mut least = None;
        let mut decided = None;
        for (i, f) in facts::of_card_script(script).iter() {
            if decided == Some(*i) {
                continue;
            }
            if let Some(kind) = self.facts(f) {
                decided = Some(*i);
                least = Some(least.map_or(kind, |least: OutKind| least.min(kind)));
            }
        }
        least
    }

    fn facts(&self, f: &EffectFacts) -> Option<OutKind> {
        // Not classified (`rules::classified`): never played by the rules yet.
        if !f.classified {
            return None;
        }
        if f.draws {
            return Some(OutKind::Draw);
        }
        let search = f.search?;
        let into = match search.to {
            Zone::Hand => true,
            // Back into the deck (Sacred Ash) finds nothing for the turn.
            Zone::Deck => false,
            _ => self.to_play,
        };
        let pool = match search.from {
            Zone::Deck => (self.in_deck, OutKind::Search),
            Zone::Discard => (self.in_discard, OutKind::Recovery),
            _ => return None,
        };
        (into && pool.0.iter().any(|card| search.filter.passes(card))).then_some(pool.1)
    }
}

/// Whether the script requires this card before it can be used, read by DSL word: a cost or
/// step that discards one of its kind (a discard with a filter; a discard by count, any card,
/// requires none), or a condition that reads its name in play while none of that name is
/// (`in_play`).
fn requires(script: &'static Script, card: &Card, in_play: &[&str]) -> bool {
    Requirements::of(script).require(card, in_play)
}

/// What a script requires (`requires`), read from its DSL words once: the names its
/// conditions read in play, and the filters of its discards of a kind.
struct Requirements<'s> {
    named: Vec<&'static str>,
    discards: Vec<&'s crate::engine::Filter>,
}

impl Requirements<'static> {
    fn of(script: &'static Script) -> Self {
        profile!("outs: requirements read");
        let mut named: Vec<&'static str> = script
            .conditions
            .iter()
            .filter_map(|c| c.named_in_play())
            .collect();
        let mut discards = Vec::new();
        for (_, f) in facts::of_card_script(script).iter() {
            named.extend(f.condition.and_then(Condition::named_in_play));
            if let Some(d) = f.discard
                && !d.filter.is_any()
            {
                discards.push(d.filter);
            }
        }
        Requirements { named, discards }
    }

    /// Whether the script requires this card (`requires`).
    fn require(&self, card: &Card, in_play: &[&str]) -> bool {
        profile!("outs: requires");
        self.named
            .iter()
            .any(|&name| card.name == name && !in_play.contains(&name))
            || self.discards.iter().any(|filter| filter.passes(card))
    }
}

/// The scripts of the activated Abilities of the player's Pokémon in play that can still be
/// used this turn: that Pokémon hasn't used it, nor any Pokémon one of the same name limit.
pub(super) fn usable_in_play(cards: &Cards, state: &State, player: Player) -> Vec<&'static Script> {
    usable_in_play_named(cards, state, player, None)
        .into_iter()
        .map(|(script, _)| script)
        .collect()
}

/// As `usable_in_play`, each with the name its Ability is limited to once a turn by, if any;
/// the Pokémon whose Ability is being used (`in_use`) counted as having used it.
pub(super) fn usable_in_play_named(
    cards: &Cards,
    state: &State,
    player: Player,
    in_use: Option<Id>,
) -> Vec<(&'static Script, Option<&'static str>)> {
    profile!("outs: usable_in_play");
    let me = &state.players[player as usize];
    let mut used = abilities_used_this_turn(state);
    if let Some(pk) = in_use.and_then(|id| {
        me.active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack.contains(&id))
    }) {
        used.push(pk.stack[0]);
    }
    let ability_of = |pk: &crate::game::state::Pokemon| {
        let card = cards.of_print(state.print_of(*pk.stack.last()?)?)?;
        match &cards::of(&card.id)?.effect {
            CardEffect::Pokemon(pokemon) => pokemon.ability.as_ref().filter(|a| a.trigger.is_none()),
            CardEffect::Item(_)
            | CardEffect::Supporter(_)
            | CardEffect::Energy(_)
            | CardEffect::Tool
            | CardEffect::Stadium => None,
        }
    };
    let in_play: Vec<_> = me.active.iter().chain(&me.bench).collect();
    let limit_used = |name: &str| {
        in_play.iter().any(|pk| {
            used.contains(&pk.stack[0]) && ability_of(pk).is_some_and(|a| a.one_per_turn_named == Some(name))
        })
    };
    in_play
        .iter()
        .filter(|pk| !used.contains(&pk.stack[0]))
        .filter_map(|pk| ability_of(pk))
        .filter(|a| !a.one_per_turn_named.is_some_and(limit_used))
        .map(|a| (&a.script, a.one_per_turn_named))
        .collect()
}
