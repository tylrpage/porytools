//! Sure-out groups (M6 34, `docs/solver.md`, "Sure-out groups and the rules before a draw",
//! steps 4 and 5): the player's draw in the horizon's turn valued from counts instead of hand
//! by hand, for a goal that reads only the hand by "at least" counts.
//!
//! **Sure outs.** A drawn card that by itself gets one of the goal's cards into the hand for
//! sure: a goal card, or a **sure search**, an Item whose whole effect is "search your deck
//! for up to 1 card that passes this filter, put it into your hand, then shuffle", with no
//! condition and no cost but discarding cards of any kind from the hand (Poké Pad, Fighting
//! Gong, Ultra Ball). It finds a goal part when its filter passes a print of that part. Sure
//! searches that find the same parts are **interchangeable**: one kind.
//!
//! **Which draws.** The player's, in the horizon's turn, not the opening hand, from a deck
//! whose contents the player knows (so a goal card not drawn is in the deck).
//!
//! **Tracked cards.** The goal's prints, the sure searches, the other outs and the cards an
//! out not spent requires (`outs.rs`), and every card that isn't **harmless here**: a card
//! whose use this turn has an effect that moves a card between zones
//! (`inert::harmless_script`), that an out not spent requires (a discard filter other than
//! "any card", a name read in play; `outs::required`, read from the position, M6a 15), or that
//! the goal names (`Thin::unread`). The rest are harmless: playing one has no effect on the hand
//! but taking it out, discarding one for a cost takes any card, and a search may find one
//! in the deck. Classes are as the chance's outcomes merge prints (alike or inert cards); a
//! class with a tracked print is tracked, and a goal print or a sure search's print must be
//! a class of its own.
//!
//! **The groups**, built from count vectors, never by listing hands: how many of each
//! tracked class are drawn, and how many harmless cards. A vector's chance is the
//! multivariate hypergeometric over those sizes, the sum of its hands' chances. A vector is
//! **covered** when the sure searches in the hand after the draw (drawn or already there)
//! can be matched to the goal cards still short (each finds one card of a part it finds; a
//! part short by k needs k copies left in the deck), and Ultra Ball's cost fits by count:
//! with H cards in the hand, K goal cards kept and P searches played, H − K − P ≥ the cards
//! their costs discard (each kind at its dearest, the cheapest matching). Covered vectors are
//! grouped by the counts capped: each part's at what it is short before the draw, each kind
//! of sure search at the goal cards still short after it; whether a vector is covered reads
//! only those. A vector that isn't covered is a group of its own, keyed by every tracked
//! class's count.
//!
//! **Why a covered group is worth 1.** One example hand is searched. When it is worth 1, its
//! sure line (`Search::sure_line`) is checked to read only the group's counts
//! (`Draw::line_reads_counts`):
//! - its commands only play sure searches, no more of each kind than every hand of the group
//!   holds (the capped count, plus the copies already in the hand);
//! - its picks from the deck are goal cards of a part drawn below its cap (so drawn exactly
//!   as often in every hand, with the same copies left in the deck), within those copies,
//!   one per search played;
//! - its other answers are discards from the hand; with K the goal cards it keeps (each
//!   part's count less the copies picked), H − K − P is at least what the searches played
//!   discard, each at its kind's dearest.
//!
//! In a hand of the group, each search the line plays is matched to one of the same kind in
//! that hand, which finds the same goal card. An Item's legality reads the hand (it holds
//! the search) and, for a discard cost, enough other cards; a search needs a card in the
//! deck, and the goal card it takes is there. A search offers every card of the deck that
//! passes its filter, so it offers the goal card (least 0, most 1, in every hand). A discard
//! takes any cards: at each discard the hand holds H − (discarded so far) − 1 cards besides
//! the card played, of which K + (found so far) + (searches still to play) = K + P − 1 are
//! kept, so the spare cards cover the discard while H − K − P covers every discard so far; a
//! hand discards its own spare cards, which no later step reads. At the end the hand holds
//! each part's kept copies and the ones picked, so the goal holds. Every hand of the group is
//! worth at most 1, and this line gets it 1.
//!
//! **Why a group that isn't covered is worth its example's value** (rule 5), when
//! `Draw::harmless_cant_matter` holds. Its hands have the same count of every tracked class
//! in the hand and the deck, the same hand before the draw and the same deck size; they
//! differ only by which harmless cards they drew. Take a best line of one hand (a strategy:
//! commands, picks, and the later draw's outcomes). Leave out its plays of harmless cards:
//! they take a card out of the hand and do nothing else (the goal only counts cards in the
//! hand, at least, and freeing a Bench place or the turn's Energy never hurts); its discards
//! take spare cards by count, the same in every hand. Its searches that would take a
//! harmless card from the deck: while a later draw is still to come, each search card in the
//! hand finds a goal card still short with a copy in the deck, and taking that card instead
//! is at least as good (couple the later draw by swapping the two cards: the hand ends with
//! the goal card where it would have held the harmless one, or with both). After the last
//! draw nothing reads the deck's harmless cards. With at most one later draw, every search
//! the line plays before it is in the hand at the group. What is left reads only tracked
//! cards and counts, so the same strategy is open in every hand of the group, with the same
//! chances at the later draw (the same tracked counts and deck size), and every hand is worth
//! the same. Otherwise the group falls back to its hands.
//!
//! **Falling back**: a group's hands, enumerated from its vectors by class, each checked by
//! line reuse or searched (`Search::add_by_line_reuse`).
//!
//! **Two users.** The two "Why" arguments above and the falling back are the reference search's
//! (`Search::by_sure_out_groups`), which values a group under best play. The line rules
//! (`rules.rs`) build the same groups and value each by the line from its example hand, with
//! neither `harmless_cant_matter` nor `line_reads_counts`: their argument is
//! `docs/solver.md`, "One model", "Exactness".

use std::collections::HashMap;

use crate::card_data::{Card, Cards};
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Chance, ChanceKind, ChoiceKind, Command, Effect, Filter, Outcome, Pause, Pick, Session};
use crate::game::Print;
use crate::game::action::Zone;
use crate::profile::profile;

use super::facts;
use super::groups::Step;
use super::inert::{harmless_script, supporter_spent_or_playing};
use super::outs::{OutKind, given_in_play, outs_at, usable_in_play, usable_in_play_named, usable_script};
use super::pieces::Need;
use super::reach::names;
use super::{Goal, GroupCards, Search, SolveError, Sum, choose};

/// A goal part in the hand.
struct Part {
    /// Its classes (tracked).
    classes: Vec<usize>,
    at_least: u32,
    /// Copies in the hand before the draw.
    in_hand: u32,
    /// Copies in the pool.
    pool: u32,
}

impl Part {
    fn missing(&self) -> u32 {
        self.at_least.saturating_sub(self.in_hand)
    }
}

/// Interchangeable sure searches: the prints that find the same goal parts.
struct Sure {
    /// Their classes (tracked).
    classes: Vec<usize>,
    /// The most cards one's cost discards from the hand.
    cost: u32,
    /// The parts they find.
    finds: Vec<usize>,
    /// Copies in the hand before the draw.
    in_hand: u32,
}

/// A class of the pool's prints, as the chance's outcomes merge them.
struct Class {
    prints: Vec<(Print, u32)>,
    size: u32,
    /// Copies in the hand before the draw.
    in_hand: u32,
    /// For a card that can search the deck: the parts its searches find.
    searches: Option<Vec<usize>>,
    /// For a sure search: the cards its cost discards.
    cost: u32,
    /// What it is to the goal, for a draw group's name.
    role: Role,
    /// For harmless cards tracked while a shuffle is still to come (M6a 11): how many more of
    /// them can be played before it; `None` for no limit (Items, and every class in the
    /// `Prizes` chance).
    cap: Option<Option<u32>>,
    /// Harmless, tracked only as prints seen going back into the deck (their prize weights
    /// aren't even): the exactness check counts it with the harmless cards (M6a 25).
    listed_harmless: bool,
    /// A card of a way left counted up to its cap (M6b 10): its cards past the cap count with
    /// the harmless cards in a group's key.
    way_cap: bool,
    /// A thinnable class (#81, `Thinners`): how many of its cards left in the deck are enough
    /// for the rest of the turn. A group keeps its count apart only below that; at or above
    /// it, its cards count with the harmless cards.
    enough: Option<u32>,
}

/// Whether a getting rule can play a card with this usable script this turn, beside the outs
/// (`docs/solver.md`, "One model", "Exactness", "Tracked and the rest"): a search of the deck
/// (rule 2's, rule 3's played or kept, rule 5's thin, a harmless search before a shuffle, a
/// search into play) or a recovery into the hand (M6b 28), whatever it finds now. Read from the
/// card file, never from what the deck or the discard pile holds, so it only ends when the
/// card stops being usable (a Supporter once the turn's is spent).
fn rule_plays(script: Option<&Script>) -> bool {
    script.is_some_and(|script| {
        facts::of_script(script).any(|f| {
            f.search
                .is_some_and(|x| x.from == Zone::Deck || x.from == Zone::Discard && x.to == Zone::Hand)
        })
    })
}

/// A thinnable class's key in a group whose deck keeps enough of it (`Class::enough`).
const ENOUGH: u32 = u32::MAX;

impl Class {
    /// Whether a thinnable class leaves enough of its cards in the deck with `k` of them drawn
    /// (or prized).
    fn left_enough(&self, k: u32) -> bool {
        self.enough.is_some_and(|n| self.size - k >= n)
    }
}

/// What a tracked class is to the goal, for a draw group's name by its outs.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Role {
    /// A goal part's cards.
    Part(usize),
    /// Searches that find these goal parts.
    Search(Vec<usize>),
    /// Another out (a draw, a search for an out).
    Out,
    /// A requirement card (the Basic Fighting Energy Lunar Cycle discards).
    Requirement,
    /// A thinnable class (#81): named as drawn when a group keeps it apart.
    Thinnable,
    /// Tracked, but no out: left out of the name.
    Other,
}

/// A draw valued by sure-out groups.
pub(super) struct Draw {
    /// Whether the cards go to the prizes (the first deck search's `Prizes` chance), not the
    /// hand.
    pub(super) prizes: bool,
    /// Whether a group may be covered: a draw from a deck the player knows.
    can_cover: bool,
    /// With prints seen going back into the deck before the first search: the prizes, and
    /// each class's weight of k of its cards prized (the tracked classes', then the harmless
    /// cards'), as the engine weighs a split (`docs/engine.md`, "Exact after seen cards go back
    /// in").
    weights: Option<(u32, Vec<Vec<f64>>)>,
    /// With weights, each harmless class's own when it is a listed print (the `Prizes`
    /// chance's harmless listed prints, M6a 19), for an example the record allows.
    harmless_weights: Vec<Option<Vec<f64>>>,
    count: u32,
    /// Cards in the hand after the draw.
    hand: u32,
    all: u32,
    parts: Vec<Part>,
    sures: Vec<Sure>,
    /// The tracked classes, counted one by one in a vector.
    tracked: Vec<Class>,
    /// The harmless cards' classes, counted together.
    harmless: Vec<Class>,
    /// The prints of the playable classes with a limit, tracked while a shuffle is still to
    /// come: what a hand draws past the limit goes back with the shuffle like a harmless card.
    capped: Vec<Print>,
    /// Each print of the pool: the goal part or the kind of sure search it is in.
    part_of: Vec<(Print, Option<usize>, Option<usize>)>,
    /// What `harmless_cant_matter` reads that every hand shares: whether harmless cards are
    /// known to be read only by count, how many draws may still come after this one, and
    /// the parts the searches of the Pokémon in play find.
    unread: bool,
    draws_left: u32,
    in_play_searches: Vec<Vec<usize>>,
}

/// The cards the pieces line rules' ways left read at a draw (M6b 10, `rules/piece_outs.rs`), each
/// counted exactly or up to a cap (an Energy card of a short type, up to the cards one
/// attachment needs, less those in the hand).
#[derive(Default, Debug)]
pub(super) struct PiecesTracked {
    pub(super) prints: Vec<(Print, Option<u32>)>,
    /// Whether a way left reads the turn's manual attachment: an Energy card is then never a
    /// harmless play.
    pub(super) attachment_read: bool,
    /// The cards a board rule can play whatever the ways left read (`Rules::board_plays`):
    /// tracked, never the rest, but no out.
    pub(super) board_plays: Vec<Print>,
    /// The Stadiums of the decklist that are ways (#127): the goal's Stadium, a Stadium that
    /// may turn off what stops X, or one that may replace a Stadium in play that lowers what a
    /// way can do. A Stadium thin is held back for one of another name (`Thin::thin_play`).
    pub(super) stadium_ways: Vec<Print>,
}

impl PiecesTracked {
    /// `None`: no way left reads the print; `Some(None)`: counted exactly; `Some(Some(n))`: up
    /// to `n`.
    pub(super) fn cap(&self, print: &str) -> Option<Option<u32>> {
        self.prints.iter().find(|(p, _)| p == print).map(|(_, cap)| *cap)
    }
}

/// A group: its key, whether it is covered, its vectors and its chance.
pub(super) struct Group {
    key: Vec<u32>,
    pub(super) covered: bool,
    vectors: Vec<Vec<u32>>,
    pub(super) chance: f64,
}

impl Search<'_> {
    /// The draw, when sure-out groups value it.
    pub(super) fn sure_out_draw(&self, s: &Session, chance: &Chance) -> Option<Draw> {
        let needs = hand_parts(self.goal)?;
        self.draw_groups(s, chance, &needs, false, true, None, false, false)
    }

    /// A chance step of the player's in the horizon's turn split into groups by counts, for
    /// `needs` (what the ways left of the line's alternative need in the hand), for
    /// the line rules: their draws, and with `unknown_prizes` also those before the first deck
    /// search and that search's `Prizes` chance, whose cards go to the prizes (M6a 09). Before
    /// the first search no group is covered: a search after it opens the `Prizes` chance.
    /// `classes`: prints merged as the chance's outcomes merge them (alike or inert cards).
    /// `playable`: while a shuffle-and-draw Supporter is still to come, harmless cards the line
    /// plays before it are counted by class, each up to its limit (`Playable`, M6a 11); `None`
    /// when a class merges different cards that would need it (build without classes). It
    /// holds the prints an earlier draw the line is inside counts together (the harmless
    /// stack): such a kind the hand already holds its limit of is counted with the rest.
    /// `thinning`: the harmless cards rule 5's thin could still take out of the deck are kept
    /// apart by class, as many left as the turn could still use (`Thinners`, #81), in draws
    /// and in the `Prizes` chance alike.
    /// `rest`: the line rules' draws, which count **the rest** together (`GLOSSARY.md`): every
    /// card that is no card a way needs, no out not spent, no requirement card of one and no
    /// card a line rule can play or read this turn (`Search::rule_plays`), whatever its own
    /// effect and whatever the decklist. Without it (the reference search), only the harmless
    /// cards are counted together: its best play may play any card.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_groups(
        &self,
        s: &Session,
        chance: &Chance,
        needs: &[Need],
        unknown_prizes: bool,
        classes: bool,
        playable: Option<&[Print]>,
        thinning: bool,
        rest: bool,
    ) -> Option<Draw> {
        self.draw_groups_for(
            s,
            chance,
            needs,
            unknown_prizes,
            classes,
            playable,
            thinning,
            rest,
            None,
        )
    }

    /// As `draw_groups`, for the pieces line rules when `pieces` is given (M6b 10,
    /// `rules/piece_outs.rs`): `needs` is empty (an `and`'s In hand cards come in `pieces`), the
    /// cards the ways left read are tracked, each up to its cap, and no group is covered.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_groups_for(
        &self,
        s: &Session,
        chance: &Chance,
        needs: &[Need],
        unknown_prizes: bool,
        classes: bool,
        playable: Option<&[Print]>,
        thinning: bool,
        rest: bool,
        pieces: Option<&PiecesTracked>,
    ) -> Option<Draw> {
        profile!("sure outs: draw groups");
        let (player, count, prizes) = match chance.kind {
            ChanceKind::Cards { player, count } => (player, count, false),
            ChanceKind::Prizes { player, count } if unknown_prizes => (player, count, true),
            _ => return None,
        };
        if !self.speed_ups.sure_out_groups
            || player != self.player
            || s.state().turn != self.last_turn
            || (chance.unknown.is_some() && !unknown_prizes)
            || (!prizes && self.opening_hand(s, chance))
        {
            return None;
        }
        // The prints seen going back into the deck, whose prize weights aren't even.
        let listed = chance
            .unknown
            .as_ref()
            .map_or(&[][..], |u| u.weights.0.as_slice());
        let state = s.state();
        let me = &state.players[self.player as usize];
        let pool: Vec<&(Print, u32)> = chance.pool.iter().filter(|(_, n)| *n > 0).collect();
        let all: u32 = pool.iter().map(|(_, n)| n).sum();
        if count > all {
            return None;
        }
        let card_of = |print: &str| self.cards.of_print(print);
        let in_hand = |print: &str| {
            me.hand
                .iter()
                .filter(|&&id| state.print_of(id) == Some(print))
                .count() as u32
        };
        let decklist = s.record().start.players[self.player as usize]
            .deck
            .contents
            .as_ref()?;
        let outs = outs_at(
            self.cards,
            &self.needs,
            state,
            self.player,
            Some(decklist),
            self.speed_ups.ability_copies,
        );
        let spent = supporter_spent_or_playing(state, self.cards, self.player);
        let given = given_in_play(self.cards, state, self.player, decklist);
        let usable = |card: &Card| usable_script(card, spent, &given);
        let required = self.required(s);
        // Read by a way: the goal names it, the ways on the board track it, or an out not spent
        // requires it.
        let read = |print: &str, card: &Card| {
            required.card(card)
                || self.needs.names(print, card)
                || pieces.is_some_and(|p| p.cap(print).is_some())
        };
        // A recovery in the decklist that could take back an Energy card a way reads: a Tool that
        // lowers the Retreat Cost may then cost a way the Energy a retreat would discard
        // (`Rules::thin_costs`). Decklist-wide here, so it errs toward tracking the Tool.
        let energy_recovered = || {
            decklist.iter().any(|(p, _)| {
                card_of(p).and_then(&usable).is_some_and(|script| {
                    script.steps.iter().any(|e| {
                        e.facts().search.is_some_and(|f| {
                            f.from == Zone::Discard
                                && f.to == Zone::Hand
                                && decklist.iter().any(|(q, _)| {
                                    card_of(q).is_some_and(|energy| {
                                        energy.kind == crate::card_data::Kind::Energy
                                            && f.filter.passes(energy)
                                            && read(q, energy)
                                    })
                                })
                        })
                    })
                })
            })
        };
        // The line rules' Tool thin, counted by its kind (`Playable`): one whose card file only
        // helps the ways left or is read by none (`thin::free_effect`), the same verdict for every
        // such Tool on this board but where a recovery could take back what a lower Retreat
        // Cost keeps from the discard pile (#127).
        let free_tool = |def: &cards::CardDef| {
            super::thin::free_effect(Some(def))
                && (!super::thin::lowers_retreat(Some(def)) || !energy_recovered())
        };
        // The decklist's one Stadium the line rules may thin (supported, its card file a
        // Stadium's), counted by its kind up to the turn's Stadium play (`Playable`): with
        // another, which one a hand holds could change the line, so each is tracked.
        let thin_stadium = |card: &Card| {
            super::thin::known(card)
                && cards::of(&card.id).is_some_and(|d| matches!(d.effect, CardEffect::Stadium))
        };
        let lone_stadium = |card: &Card| {
            thin_stadium(card)
                && decklist
                    .iter()
                    .filter_map(|(p, _)| card_of(p))
                    .all(|other| !thin_stadium(other) || other.name == card.name)
        };
        // A Tool or Stadium the line rules may play as a thin that the draw groups don't count by
        // its kind: tracked, never the rest (#127: the line rules play a Stadium for every goal,
        // and a Tool judged by what it does on the board).
        let thin_tracked = |card: &Card| match cards::of(&card.id) {
            Some(def) if matches!(def.effect, CardEffect::Stadium) => {
                super::thin::known(card) && (pieces.is_some() || !lone_stadium(card))
            }
            Some(def) if matches!(def.effect, CardEffect::Tool) => {
                super::thin::known(card) && !free_tool(def)
            }
            _ => false,
        };
        // Harmless: a card that may be played as thinning before a shuffle (its play changes
        // nothing). Before the rest (M6b 39), the only cards counted together.
        let thinning_play = |print: &str, card: &Card| {
            if let Some(pieces) = pieces {
                // Tracked by the ways left, or a Tool whose play may change something a way
                // reads (`free_tool`, #120). A Stadium is tracked (`board_plays`).
                return pieces.cap(print).is_none()
                    && !required.card(card)
                    && usable(card).is_none_or(harmless_script)
                    && match cards::of(&card.id) {
                        Some(def) if matches!(def.effect, CardEffect::Stadium) => false,
                        Some(def) if matches!(def.effect, CardEffect::Tool) => free_tool(def),
                        _ => true,
                    };
            }
            self.thin
                .as_ref()
                .is_some_and(|thin| thin.unread(&self.needs, print, card, &required))
                && usable(card).is_none_or(harmless_script)
                // With the line rules (`rest`), a Tool as on the board and no Stadium (tracked);
                // for the reference search's coupling, a Tool's or Stadium's card file only when
                // its play changes nothing here.
                && match cards::of(&card.id) {
                    Some(def) if rest && matches!(def.effect, CardEffect::Stadium) => lone_stadium(card),
                    Some(def) if rest && matches!(def.effect, CardEffect::Tool) => free_tool(def),
                    Some(def) if matches!(def.effect, CardEffect::Tool | CardEffect::Stadium) => self
                        .thin
                        .as_ref()
                        .is_some_and(|thin| thin.plays_to_no_effect(Some(def))),
                    _ => true,
                }
        };
        // Not read by the ways left: no card a way needs and no requirement card of an out not
        // spent.
        let unread = |print: &str, card: &Card| {
            !required.card(card)
                && match pieces {
                    Some(pieces) => pieces.cap(print).is_none(),
                    None => !self.needs.names(print, card),
                }
        };
        // The rest (`rest`): unread, and no card a line rule can play this turn. The outs are
        // tracked on top (below). The reference search counts only the harmless cards together.
        let in_rest = |print: &str, card: &Card| {
            if rest {
                unread(print, card)
                    && !rule_plays(usable(card))
                    && !pieces.is_some_and(|p| p.board_plays.iter().any(|q| q == print))
                    && !thin_tracked(card)
            } else {
                thinning_play(print, card)
            }
        };
        let harmless_card = |print: &str, card: &Card| in_rest(print, card) && thinning_play(print, card);
        // In the `Prizes` chance too (M6a 24): which playable cards are prized changes how
        // many a later draw can bring for the line to play before the shuffle.
        let limits = playable.and_then(|together| {
            self.playable_before_a_shuffle(s, &pool, &harmless_card, pieces.is_some(), together)
        });

        // The thinning option (`Thinning`): a level with no thinning search keeps no thinnable
        // class apart, and one with no harmless play no playable kind.
        let thinners = (thinning && self.thinning.searches())
            .then(|| self.thinners(s, chance, &pool, prizes, decklist, &usable, &in_hand))
            .flatten();

        // Each print's goal part, and its sure search's cost and filter.
        let part_of_print =
            |print: &str, card: &Card| needs.iter().position(|need| names(need.cards, print, card));
        let mut parts_prints: Vec<Vec<usize>> = vec![Vec::new(); needs.len()];
        let mut sure_prints: Vec<(Vec<usize>, u32, Vec<usize>)> = Vec::new();
        let mut tracked_print = vec![false; pool.len()];
        let mut listed_harmless = vec![false; pool.len()];
        let mut pieces_capped = vec![false; pool.len()];
        let mut harmless_print = vec![false; pool.len()];
        for (i, (print, _)) in pool.iter().enumerate() {
            let card = card_of(print)?;
            if let Some(k) = part_of_print(print, card) {
                if needs
                    .iter()
                    .skip(k + 1)
                    .any(|need| names(need.cards, print, card))
                {
                    // Parts that share a print would need one card counted twice.
                    return None;
                }
                parts_prints[k].push(i);
                tracked_print[i] = true;
                continue;
            }
            if let Some((cost, filter)) = sure_search(card) {
                let finds = finds_parts(&[filter], &pool, self.cards, &part_of_print);
                if !finds.is_empty() {
                    match sure_prints.iter_mut().find(|(_, _, f)| *f == finds) {
                        Some((prints, most, _)) => {
                            prints.push(i);
                            *most = (*most).max(cost);
                        }
                        None => sure_prints.push((vec![i], cost, finds)),
                    }
                    tracked_print[i] = true;
                    continue;
                }
            }
            // A Supporter can't be played once the turn's is played or being played, and while
            // a shuffle is still to come, a shuffle-and-draw Supporter that draws no more than
            // one in the hand no longer helps: rule 7 plays the larger draw.
            let spent_out = playable.is_some()
                && (spent && card.is_supporter()
                    || limits.is_some() && self.drawing_no_more(state, print, card));
            // A requirement card only while an out not spent requires it (`outs::required`).
            let out = !spent_out
                && match outs.kind_of(print) {
                    Some(OutKind::Requirement) => required.card(card),
                    Some(_) => true,
                    None => false,
                };
            let spent_unread = spent_out
                && match pieces {
                    Some(pieces) => pieces.cap(print).is_none() && !required.card(card),
                    None if rest => unread(print, card),
                    None => self
                        .thin
                        .as_ref()
                        .is_some_and(|thin| thin.unread(&self.needs, print, card, &required)),
                };
            // Counted with the rest, and harmless (played as thinning before a shuffle, by its
            // kind's limit); a spent Supporter is both, with no limit (`Playable::cap`).
            let harmless = in_rest(print, card) || spent_unread;
            harmless_print[i] = harmless_card(print, card) || spent_unread;
            // A print seen going back into the deck is tracked in a draw: its hands' later
            // chances differ by which copies they drew. In the `Prizes` chance a harmless one
            // is counted with the harmless cards, its weights convolved with theirs: after it
            // the deck is known and nothing reads the weights again (M6a 19).
            let listed_here = listed.iter().any(|(p, _)| p == print) && !(prizes && harmless && !out);
            let weighed = listed_here;
            // A card of a way left with a cap is tracked up to it (below), unless tracked
            // anyway.
            let capped_way = pieces.and_then(|p| p.cap(print)).is_some_and(|cap| cap.is_some());
            if capped_way
                && !out
                && !weighed
                && usable(card).is_none_or(harmless_script)
                && !required.card(card)
            {
                pieces_capped[i] = true;
            }

            tracked_print[i] = (out || !harmless || weighed) && !pieces_capped[i];
            listed_harmless[i] = listed_here && harmless && !out;
        }

        // The classes: a class with a tracked print is tracked.
        let mode = self.class_mode(s, chance).filter(|_| classes);
        let mut classes: Vec<(Option<u32>, Vec<usize>)> = Vec::new();
        for (i, (print, _)) in pool.iter().enumerate() {
            let class = mode.map(|mode| self.keys.print_class(print, mode));
            match classes.iter_mut().find(|(c, _)| class.is_some() && *c == class) {
                Some((_, members)) => members.push(i),
                None => classes.push((class, vec![i])),
            }
        }
        let own = |i: usize| {
            parts_prints.iter().any(|p| p.contains(&i)) || sure_prints.iter().any(|(p, _, _)| p.contains(&i))
        };
        let weighed = |i: usize| listed.iter().any(|(p, _)| *p == pool[i].0);
        // The thinnable classes (#81): an untracked class whose cards a search still usable
        // could take out of the deck, by which searches can take them (Hariyama and Makuhita
        // when only Poké Pad takes both). Cards the outcomes merge must be taken by the same
        // searches, else the draw is built without classes; a print seen going back keeps
        // its own class (its prize weights).
        // A class counted up to a limit (`Playable`, a way's cap) keeps its own.
        // The limit of a harmless card's kind (`Playable`); a card of the rest that isn't
        // harmless is never played before the shuffle.
        let playable_cap = |i: usize| {
            limits
                .as_ref()
                .filter(|_| harmless_print[i] && self.thinning.harmless_plays())
                .and_then(|l| card_of(&pool[i].0).and_then(|c| l.cap(&pool[i].0, c)))
        };
        let limited = |i: usize| pieces_capped[i] || playable_cap(i).is_some();
        let mut merged: Vec<(Vec<usize>, Option<Vec<usize>>)> = Vec::new();
        for (_, members) in classes {
            let taking = match &thinners {
                Some(thinners) if !members.iter().any(|&i| tracked_print[i]) => {
                    let mut each = members
                        .iter()
                        .map(|&i| card_of(&pool[i].0).map_or_else(Vec::new, |card| thinners.taking(card)));
                    let first = each.next().unwrap_or_default();
                    if each.any(|t| t != first) {
                        return None;
                    }
                    (!first.is_empty()).then_some(first)
                }
                _ => None,
            };
            let joins = |m: &[usize]| taking.is_some() && !m.iter().any(|&i| weighed(i) || limited(i));
            match merged
                .iter_mut()
                .find(|(m, t)| *t == taking && joins(m) && joins(&members))
            {
                Some((m, _)) => m.extend(members),
                None => merged.push((members, taking)),
            }
        }
        let mut tracked: Vec<Class> = Vec::new();
        let mut harmless: Vec<Class> = Vec::new();
        let mut capped: Vec<Print> = Vec::new();
        let mut class_of_print = vec![usize::MAX; pool.len()];
        for (members, taking) in &merged {
            if members.len() > 1 && members.iter().any(|&i| own(i) || weighed(i)) {
                // A goal print or a sure search's print shares its class.
                return None;
            }
            let mut searches: Option<Vec<usize>> = None;
            for &i in members {
                let found = card_of(&pool[i].0)
                    .and_then(usable)
                    .and_then(deck_search_filters)
                    .map(|filters| finds_parts(&filters, &pool, self.cards, &part_of_print));
                if let Some(found) = found {
                    if members.len() > 1 {
                        return None;
                    }
                    searches = Some(found);
                }
            }
            let cost = members
                .iter()
                .filter_map(|&i| card_of(&pool[i].0).and_then(sure_search))
                .map(|(cost, _)| cost)
                .max()
                .unwrap_or(0);
            let part = parts_prints
                .iter()
                .position(|p| members.iter().any(|i| p.contains(i)));
            let sure = sure_prints
                .iter()
                .find(|(p, _, _)| members.iter().any(|i| p.contains(i)))
                .map(|(_, _, finds)| finds.clone());
            // A class of different cards is inert ones the outcomes merge: none does anything
            // now, so none is an out here.
            let mut card_names: Vec<&str> = members
                .iter()
                .filter_map(|&i| card_of(&pool[i].0).map(|c| c.name.as_str()))
                .collect();
            card_names.sort_unstable();
            card_names.dedup();
            let inert = card_names.len() > 1;
            let role = match (part, sure, &searches) {
                (Some(k), _, _) => Role::Part(k),
                (None, Some(finds), _) => Role::Search(finds),
                (None, None, Some(finds)) if !finds.is_empty() => Role::Search(finds.clone()),
                _ if inert => Role::Other,
                _ if members.iter().any(|&i| {
                    outs.kind_of(&pool[i].0)
                        .is_some_and(|kind| kind != OutKind::Requirement)
                }) =>
                {
                    Role::Out
                }
                _ if members.iter().any(|&i| {
                    outs.kind_of(&pool[i].0) == Some(OutKind::Requirement)
                        && card_of(&pool[i].0).is_some_and(|c| required.card(c))
                }) =>
                {
                    Role::Requirement
                }
                // A card of a way left (M6b 10): Switch, an Energy of a short type.
                _ if members
                    .iter()
                    .any(|&i| pieces.is_some_and(|p| p.cap(&pool[i].0).is_some())) =>
                {
                    Role::Out
                }
                _ => Role::Other,
            };
            // While a shuffle is still to come, harmless cards the line plays before it are
            // tracked by class, each count up to its limit (`Playable`).
            let untracked = !members.iter().any(|&i| tracked_print[i]);
            // A card of a way left counted up to its cap (M6b 10): past it, a hand's copies are
            // read by no way left.
            let way_cap = members
                .iter()
                .filter(|&&i| pieces_capped[i])
                .filter_map(|&i| pieces.and_then(|p| p.cap(&pool[i].0)).flatten())
                .max();
            // A thinnable class keeps apart how many stay in the deck below what is enough; a
            // class where every outcome leaves enough is harmless as before.
            let size: u32 = members.iter().map(|&i| pool[i].1).sum();
            let enough = taking
                .as_ref()
                .zip(thinners.as_ref())
                .map(|(taking, thinners)| thinners.enough(taking))
                .filter(|&n| size - count.min(size) < n);
            // Thinnable and counted up to a limit too: counted exactly.
            let thin_exact = enough.is_some() && members.iter().any(|&i| limited(i));
            let cap = match &limits {
                _ if thin_exact => Some(None),
                _ if untracked && way_cap.is_some() => {
                    if inert {
                        return None;
                    }
                    if prizes { Some(None) } else { Some(way_cap) }
                }
                Some(_) if untracked => {
                    let cap = playable_cap(members[0]);
                    if members.iter().any(|&i| playable_cap(i) != cap) || cap.is_some() && inert {
                        // A class of different cards may be played differently.
                        return None;
                    }
                    // A prized card is never drawn: the `Prizes` chance counts a playable
                    // class exactly, as the deck's count every later draw reads.
                    if prizes { cap.map(|_| None) } else { cap }
                }
                _ => None,
            };
            let enough = enough.filter(|_| !thin_exact);
            let role = if enough.is_some() || thin_exact {
                Role::Thinnable
            } else {
                role
            };
            let class = Class {
                role,
                cost,
                prints: members.iter().map(|&i| pool[i].clone()).collect(),
                size: members.iter().map(|&i| pool[i].1).sum(),
                in_hand: members.iter().map(|&i| in_hand(&pool[i].0)).sum(),
                searches,
                cap,
                way_cap: untracked && way_cap.is_some() && !thin_exact,
                enough,
                listed_harmless: cap.is_none()
                    && enough.is_none()
                    && members.iter().all(|&i| listed_harmless[i])
                    && playable_cap(members[0]).is_none(),
            };
            if let Some(Some(_)) = cap {
                capped.extend(members.iter().map(|&i| pool[i].0.clone()));
            }
            if !untracked || cap.is_some() || enough.is_some() {
                for &i in members {
                    class_of_print[i] = tracked.len();
                }
                tracked.push(class);
            } else {
                harmless.push(class);
            }
        }
        let parts: Vec<Part> = needs
            .iter()
            .zip(&parts_prints)
            .map(|(need, prints)| Part {
                classes: prints.iter().map(|&i| class_of_print[i]).collect(),
                at_least: need.count,
                in_hand: me
                    .hand
                    .iter()
                    .filter_map(|&id| state.print_of(id))
                    .filter(|p| card_of(p).is_some_and(|c| names(need.cards, p, c)))
                    .count() as u32,
                pool: prints.iter().map(|&i| pool[i].1).sum(),
            })
            .collect();
        let sures: Vec<Sure> = sure_prints
            .into_iter()
            .map(|(prints, cost, finds)| Sure {
                in_hand: prints.iter().map(|&i| in_hand(&pool[i].0)).sum(),
                classes: prints.iter().map(|&i| class_of_print[i]).collect(),
                cost,
                finds,
            })
            .collect();
        let part_of = pool
            .iter()
            .enumerate()
            .map(|(i, (print, _))| {
                let part = parts_prints.iter().position(|p| p.contains(&i));
                let class = class_of_print[i];
                let sure = sures.iter().position(|x| x.classes.contains(&class));
                (print.clone(), part, sure)
            })
            .collect();

        // What every hand shares, for `harmless_cant_matter`.
        let in_play = usable_in_play(self.cards, state, self.player);
        let mut draws_left = in_play.iter().filter(|script| draws(script)).count() as u32;
        for (print, copies) in decklist {
            if card_of(print).and_then(usable).is_some_and(draws) {
                let deck = pool.iter().find(|(p, _)| p == print).map_or(0, |(_, n)| *n);
                draws_left += (in_hand(print) + deck).min(*copies);
            }
        }
        let in_play_searches = in_play
            .iter()
            .filter_map(|script| deck_search_filters(script))
            .map(|filters| finds_parts(&filters, &pool, self.cards, &part_of_print))
            .collect();
        let (weights, harmless_weights) = weights(chance, &tracked, &harmless).unzip();
        Some(Draw {
            prizes,
            can_cover: !prizes && chance.unknown.is_none() && pieces.is_none(),
            count,
            hand: me.hand.len() as u32 + count,
            all,
            parts,
            sures,
            tracked,
            harmless,
            capped,
            part_of,
            weights,
            harmless_weights: harmless_weights.unwrap_or_default(),
            unread: self.thin.is_some(),
            draws_left,
            in_play_searches,
        })
    }

    /// The draw's value by its groups (above).
    pub(super) fn by_sure_out_groups(&self, s: &Session, draw: &Draw) -> Result<f64, SolveError> {
        let mut sum = Sum::default();
        for group in draw.groups() {
            // A group that can't happen adds nothing (`Draw::groups` already leaves them out).
            if group.chance == 0.0 {
                continue;
            }
            let by_example = group.covered || draw.harmless_cant_matter(&group.vectors[0]);
            if by_example {
                let example = draw.example(&group);
                let mut next = s.clone();
                next.call(example.clone()).expect("a possible outcome");
                let odds = self.value(&next, &[])?;
                if !group.covered {
                    sum.add(group.chance, odds);
                    continue;
                }
                if odds == 1.0
                    && let Some(line) = self.sure_line(&next)?
                    && draw.line_reads_counts(&next, &line, &group.key)
                {
                    sum.add(group.chance, 1.0);
                    continue;
                }
            }
            let members = group.vectors.iter().flat_map(|v| draw.hands(v)).collect();
            self.add_by_line_reuse(s, members, &mut sum)?;
        }
        Ok(sum.total())
    }
}

/// While a shuffle-and-draw Supporter is still to come (M6a 11): how many more harmless cards
/// of each kind the turn could still let the line play before it. The rules make every
/// harmless play right before the Supporter (`Thin::thin_play`), so a group's hands must
/// hold as many of each kind, up to its limit, for the Supporter's deck to be the same up to
/// harmless cards. A limit set too high only splits groups more; one too low would merge hands
/// that thin differently, so every limit errs high: it is what the rest of the turn could
/// still allow, read from facts no play raises (the attachment unused, the Bench room, the
/// Pokémon with room for a Tool), never less the cards of the kind
/// the hand holds (#104, `docs/solver.md`, "One model", "Exactness", "Coarser keys"). Each
/// play of a kind lowers its limit by one, so a hand that held a kind's limit at one draw
/// holds the limit at the next unless a cost discarded some. A card the line never plays as a
/// thin (a Stadium, an unsupported card, #119) has no limit: counted with the rest.
pub(super) struct Playable {
    /// 1 while the turn's Energy attachment is unused.
    energy: u32,
    /// The Bench room.
    basics: u32,
    /// The room for a Tool on the Pokémon in play, and one for each Pokémon the Bench room
    /// could still take.
    tools: u32,
    /// 1 while the turn's Stadium play is unused (#127: a Stadium is counted by its kind only
    /// when it is the decklist's one Stadium the line may thin, `lone_stadium`).
    stadium: u32,
    /// How many harmless cards of each kind the hand holds that the line can play (Energy,
    /// Basics, Tools, Stadiums).
    held: [u32; 4],
    /// The prints an earlier draw the line is inside counts together (the harmless stack).
    together: Vec<Print>,
}

impl Playable {
    /// A harmless card's limit: `Some(None)` for none (Items), `Some(Some(n))`, or `None` when
    /// the line plays no more of its kind before the shuffle. A kind an earlier draw counts
    /// together whose limit the hand already holds is counted with the rest too: every hand
    /// of this draw then holds at least what the rest of the turn can play of it (the earlier
    /// group reached the limit, and no play raises a limit); a hand below it counts the kind
    /// apart and the check (`SolveError::NotExact`) says so.
    fn cap(&self, print: &str, card: &Card) -> Option<Option<u32>> {
        if !super::thin::known(card) {
            return None;
        }
        let (cap, kind) = if card.kind == crate::card_data::Kind::Energy {
            (self.energy, 0)
        } else if card.is_basic_pokemon() {
            (self.basics, 1)
        } else if card.is_tool() {
            (self.tools, 2)
        } else if card.is_stadium() {
            (self.stadium, 3)
        } else if card.trainer.as_deref() == Some("Item") {
            return Some(None);
        } else {
            return None;
        };
        let held = self.together.iter().any(|p| p == print) && self.held[kind] >= cap;
        (cap > 0 && !held).then_some(Some(cap))
    }
}

impl Search<'_> {
    /// Whether the print is a shuffle-and-draw Supporter the goal doesn't name that draws no
    /// more than one in the player's hand does for sure, and does nothing else: for an In hand
    /// goal the larger draw is always at least as good (extra cards never lower an "at least"
    /// goal, and the passive opponent's hand is never read), so rule 7 never needs it.
    fn drawing_no_more(&self, state: &crate::game::State, print: &str, card: &Card) -> bool {
        use super::thin::draw_range;
        if self.needs.names(print, card) {
            return false;
        }
        // A Supporter that also shuffles the opponent's hand (Judge) does what the one in the
        // hand doesn't: an option of its own for the tree (owner, 2026-12-04).
        let touches_the_opponent = matches!(
            crate::cards::of(&card.id).map(|def| &def.effect),
            Some(crate::cards::CardEffect::Supporter(script))
                if script.steps.iter().any(|e| e.facts().touches_opponents_hand)
        );
        if touches_the_opponent {
            return false;
        }
        let Some((_, most)) = draw_range(self.cards, state, self.player, print) else {
            return false;
        };
        state.players[self.player as usize].hand.iter().any(|&id| {
            state
                .print_of(id)
                .and_then(|p| draw_range(self.cards, state, self.player, p))
                .is_some_and(|(fewest, _)| fewest >= most)
        })
    }

    /// The limits of `Playable`, when a shuffle-and-draw Supporter is still to come: the
    /// turn's Supporter not played and one in the hand or the pool, and the rules before a
    /// shuffle apply (`Thin`). `together`: what the earlier draws count together.
    fn playable_before_a_shuffle(
        &self,
        s: &Session,
        pool: &[&(Print, u32)],
        harmless_card: &dyn Fn(&str, &Card) -> bool,
        pieces: bool,
        together: &[Print],
    ) -> Option<Playable> {
        use crate::game::queries::{bench_limit, energy_attached_this_turn, tool_limit};
        if self.thin.is_none() && !pieces {
            return None;
        }
        let state = s.state();
        if supporter_spent_or_playing(state, self.cards, self.player) {
            return None;
        }
        let me = &state.players[self.player as usize];
        let shuffles = |print: &str| super::thin::draw_range(self.cards, state, self.player, print).is_some();
        let in_hand: Vec<(&str, &Card)> = me
            .hand
            .iter()
            .filter_map(|&id| {
                let print = state.print_of(id)?;
                Some((print, self.cards.of_print(print)?))
            })
            .collect();
        if !in_hand.iter().any(|(p, _)| shuffles(p)) && !pool.iter().any(|(p, _)| shuffles(p)) {
            return None;
        }
        let held = |kind: &dyn Fn(&Card) -> bool| {
            in_hand
                .iter()
                .filter(|(p, c)| harmless_card(p, c) && super::thin::known(c) && kind(c))
                .count() as u32
        };
        // The harmless plays bench only Basics with no Ability.
        let no_ability = |card: &Card| match cards::of(&card.id).map(|def| &def.effect) {
            Some(CardEffect::Pokemon(pokemon)) => pokemon.ability.is_none(),
            _ => true,
        };
        let energy = u32::from(!energy_attached_this_turn(state, self.player));
        let room = bench_limit(state, self.player).saturating_sub(me.bench.len()) as u32;
        let tool_room: u32 = me
            .active
            .iter()
            .chain(&me.bench)
            .map(|pk| {
                let tools = pk
                    .attached
                    .iter()
                    .filter(|&&id| {
                        state
                            .print_of(id)
                            .and_then(|p| self.cards.of_print(p))
                            .is_some_and(Card::is_tool)
                    })
                    .count();
                tool_limit(state, pk.stack[0]).saturating_sub(tools) as u32
            })
            .sum();
        Some(Playable {
            energy,
            basics: room,
            tools: tool_room + room,
            stadium: u32::from(!crate::game::queries::stadium_played_this_turn(
                state,
                self.cards,
                self.player,
            )),
            held: [
                held(&|c| c.kind == crate::card_data::Kind::Energy),
                held(&|c| c.is_basic_pokemon() && no_ability(c)),
                held(&|c| c.is_tool()),
                held(&|c| c.is_stadium()),
            ],
            together: together.to_vec(),
        })
    }
}

/// What rule 5's thin can still read of the deck's harmless cards this turn (#81,
/// `docs/solver.md`, "One model", "Exactness", "Coarser keys"): a harmless card in the deck is
/// **thinnable** while a search still usable this turn could take it out as a thin.
pub(super) struct Thinners<'a> {
    /// Each search into the hand from the deck the player could still play this turn (a card
    /// in the hand or the pool, an Ability in play not used, a search ahead in the effect
    /// being played): its filters and how many times it could be played.
    searches: Vec<(Vec<&'a Filter>, u32)>,
    /// What a class needs on top of its searches' uses: the cards the draws before the
    /// turn's last possible one could take (all the later draws but the smallest), and the
    /// unknown prizes before the first deck search.
    base: u32,
}

impl Thinners<'_> {
    /// The searches that can take the card, by index: its class among the thinnable cards.
    fn taking(&self, card: &Card) -> Vec<usize> {
        self.searches
            .iter()
            .enumerate()
            .filter(|(_, (filters, _))| filters.iter().any(|f| f.passes(card)))
            .map(|(i, _)| i)
            .collect()
    }

    /// How many cards of a class the searches `taking` can take are enough left in the deck:
    /// one for each use of those searches, and what `base` holds.
    fn enough(&self, taking: &[usize]) -> u32 {
        taking
            .iter()
            .map(|&i| self.searches[i].1)
            .fold(self.base, u32::saturating_add)
    }
}

impl Search<'_> {
    /// The thins still possible after this chance step (`Thinners`); `None` when no draw can
    /// come after it: a thin after the turn's last draw changes nothing a draw reads, so no
    /// card is thinnable. Every count errs high (more groups, never fewer hands told apart
    /// than needed), and each only falls as the turn goes on, but for the draws and thins
    /// themselves ("once enough, always enough"): a copy is counted where it is, in the hand,
    /// the pool or play, a Supporter only while the turn's isn't spent, an Ability only while
    /// not used (the one being used counts as used).
    #[allow(clippy::too_many_arguments)]
    fn thinners<'s>(
        &self,
        s: &'s Session,
        chance: &Chance,
        pool: &[&(Print, u32)],
        prizes: bool,
        decklist: &crate::game::record::Contents,
        usable: &dyn Fn(&Card) -> Option<&'static Script>,
        in_hand: &dyn Fn(&str) -> u32,
    ) -> Option<Thinners<'s>> {
        let all: u32 = pool.iter().map(|(_, n)| n).sum();
        let into_hand = |script: &'static Script| -> Vec<&'static Filter> {
            facts::of_script(script)
                .filter_map(|f| f.search)
                .filter(|search| search.from == Zone::Deck && search.to == Zone::Hand)
                .map(|search| search.filter)
                .collect()
        };
        // No draw takes more than the pool.
        let draws_most = |facts: &mut dyn Iterator<Item = facts::EffectFacts<'_>>| -> u32 {
            facts
                .filter(|f| f.draws)
                .map(|f| f.draws_most.min(all))
                .fold(0, u32::saturating_add)
        };
        let mut searches: Vec<(Vec<&'s Filter>, u32)> = Vec::new();
        let mut draws: Vec<u32> = Vec::new();
        let mut supporter_draws = 0;
        for (print, _) in decklist {
            let Some(card) = self.cards.of_print(print) else {
                continue;
            };
            let Some(script) = usable(card) else {
                continue;
            };
            let copies = in_hand(print) + pool.iter().find(|(p, _)| p == print).map_or(0, |(_, n)| *n);
            if copies == 0 {
                continue;
            }
            // One Supporter a turn.
            let supporter = card.is_supporter();
            let filters = into_hand(script);
            if !filters.is_empty() {
                searches.push((filters, if supporter { 1 } else { copies }));
            }
            let most = draws_most(&mut facts::of_script(script));
            if most > 0 {
                if supporter {
                    supporter_draws = supporter_draws.max(most);
                } else {
                    draws.extend(std::iter::repeat_n(most, copies as usize));
                }
            }
        }
        if supporter_draws > 0 {
            draws.push(supporter_draws);
        }
        let state = s.state();
        for (script, _) in usable_in_play_named(self.cards, state, self.player, s.ability_in_use()) {
            let filters = into_hand(script);
            if !filters.is_empty() {
                searches.push((filters, 1));
            }
            let most = draws_most(&mut facts::of_script(script));
            if most > 0 {
                draws.push(most);
            }
        }
        for effect in s.effects_ahead() {
            for f in effect.walk() {
                if let Some(search) = f.search
                    && search.from == Zone::Deck
                    && search.to == Zone::Hand
                {
                    searches.push((vec![search.filter], 1));
                }
            }
            let most = draws_most(&mut effect.walk());
            if most > 0 {
                draws.push(most);
            }
        }
        let smallest = *draws.iter().min()?;
        let later = draws.iter().fold(0u32, |a, &d| a.saturating_add(d)) - smallest;
        let unknown = if prizes {
            0
        } else {
            chance.unknown.as_ref().map_or(0, |u| u.prizes)
        };
        Some(Thinners {
            searches,
            base: later.saturating_add(unknown),
        })
    }
}

impl Draw {
    /// The prints a later draw must count together for this draw's groups to be exact: the
    /// harmless classes', and the playable classes' with a limit, whose cards past it go back
    /// with the shuffle.
    pub(super) fn harmless_prints(&self) -> Vec<Print> {
        self.harmless
            .iter()
            .flat_map(|c| c.prints.iter().map(|(p, _)| p.clone()))
            .chain(self.capped.iter().cloned())
            .collect()
    }

    /// The prints a later draw must count together for this group to be exact: the harmless
    /// classes', and each playable class's with a limit the group reached. Below its limit a
    /// class has the same count in every hand of the group (its key is the exact count), so
    /// a later draw may count it apart (M6a 24). A covered group draws no more: all of them.
    pub(super) fn harmless_prints_in(&self, group: &Group) -> Vec<Print> {
        if group.covered {
            return self.harmless_prints();
        }
        // And each thinnable class whose deck keeps enough of it in the group (#81): every
        // later chance step this turn keeps enough of it too, so counts it with the harmless
        // cards ("once enough, always enough").
        let reached = self
            .tracked
            .iter()
            .enumerate()
            .filter(|(c, class)| match class.cap {
                _ if class.enough.is_some() => group.key[*c] == ENOUGH,
                Some(Some(cap)) => group.key[*c] >= cap,
                _ => false,
            });
        self.harmless
            .iter()
            .chain(reached.map(|(_, class)| class))
            .flat_map(|c| c.prints.iter().map(|(p, _)| p.clone()))
            .collect()
    }

    /// Whether the draw comes from a deck the player knows (no prizes unknown in its pool, not
    /// the `Prizes` chance).
    pub(super) fn deck_known(&self) -> bool {
        self.can_cover
    }

    /// The prints of the harmless classes, which the draw counts together.
    pub(super) fn together(&self) -> Vec<Print> {
        self.harmless
            .iter()
            .flat_map(|c| c.prints.iter().map(|(p, _)| p.clone()))
            .collect()
    }

    /// What a print of the pool is counted with, for the exactness check: its tracked class,
    /// or the harmless cards (`None`); `Err` when it isn't in the pool. A harmless print
    /// tracked only as seen going back into the deck counts with the harmless cards: hands
    /// that differ only in harmless cards have the same value whichever of them went back
    /// (M6a 25, `docs/solver.md`).
    pub(super) fn bucket(&self, print: &str) -> Result<Option<usize>, ()> {
        if let Some(i) = self
            .tracked
            .iter()
            .position(|c| c.prints.iter().any(|(p, n)| p == print && *n > 0))
        {
            return Ok((!self.tracked[i].listed_harmless).then_some(i));
        }
        let harmless = self
            .harmless
            .iter()
            .any(|c| c.prints.iter().any(|(p, n)| p == print && *n > 0));
        if harmless { Ok(None) } else { Err(()) }
    }

    /// A vector's count of a part's cards, or of a kind of sure search's.
    fn of(v: &[u32], classes: &[usize]) -> u32 {
        classes.iter().map(|&c| v[c]).sum()
    }

    /// How many cards the draw takes (to the hand, or to the prizes).
    pub(super) fn drawn(&self) -> u32 {
        self.count
    }

    /// The groups, from every count vector (the tracked classes', then the harmless cards')
    /// that can happen: with weighed prizes a vector can have chance 0 (more copies prized
    /// than the record allows), and a group of only those would have an example hand the
    /// engine can't deal.
    pub(super) fn groups(&self) -> Vec<Group> {
        let mut sizes: Vec<u32> = self.tracked.iter().map(|c| c.size).collect();
        sizes.push(self.harmless.iter().map(|c| c.size).sum());
        let mut vectors = Vec::new();
        let mut v = vec![0u32; sizes.len()];
        vectors_of(&sizes, 0, self.count, &mut v, &mut vectors);
        let mut groups: Vec<Group> = Vec::new();
        // Each group's index by its key: a draw can have many groups (100,000 at a Lillie's
        // Determination with many tracked classes), so no scan.
        let mut index: HashMap<(bool, Vec<u32>), usize> = HashMap::new();
        for v in vectors {
            let chance = self.chance(&sizes, &v);
            if chance == 0.0 {
                continue;
            }
            let covered = self.can_cover && self.covered(&v);
            let key: Vec<u32> = if covered {
                let short = self.short(&v).iter().sum::<u32>();
                self.parts
                    .iter()
                    .map(|part| Self::of(&v, &part.classes).min(part.missing()))
                    .chain(self.sures.iter().map(|x| Self::of(&v, &x.classes).min(short)))
                    .collect()
            } else {
                // A playable class counts up to its limit: a card past it goes back with the
                // shuffle like any harmless card. A way's card past its cap counts with the
                // harmless cards (M6b 10), and so does a thinnable class whose deck keeps
                // enough of it (#81).
                let past: u32 = self
                    .tracked
                    .iter()
                    .zip(&v)
                    .map(|(class, &k)| match class.cap {
                        _ if class.left_enough(k) => k,
                        Some(Some(cap)) if class.way_cap => k.saturating_sub(cap),
                        _ => 0,
                    })
                    .sum();
                let harmless = self.tracked.len();
                v.iter()
                    .enumerate()
                    .map(|(c, &k)| match self.tracked.get(c) {
                        Some(class) if class.left_enough(k) => ENOUGH,
                        Some(Class {
                            cap: Some(Some(cap)), ..
                        }) => k.min(*cap),
                        None if c == harmless => k + past,
                        _ => k,
                    })
                    .collect()
            };
            match index.get(&(covered, key.clone())) {
                Some(&g) => {
                    groups[g].vectors.push(v);
                    groups[g].chance += chance;
                }
                None => {
                    index.insert((covered, key.clone()), groups.len());
                    groups.push(Group {
                        key,
                        covered,
                        vectors: vec![v],
                        chance,
                    });
                }
            }
        }
        groups
    }

    /// A count vector's chance (the classes' sizes in `sizes`): with even weights the
    /// multivariate hypergeometric over the pool (with the prizes unknown, the deck is the pool
    /// less a random set of prizes). Weighed: a split of the prizes weighs the product of its
    /// classes' weights; a draw's chance sums over the splits, each with the ways to draw `v`
    /// from the deck it leaves; a `Prizes` chance's is its split's weight.
    fn chance(&self, sizes: &[u32], v: &[u32]) -> f64 {
        let Some((prizes, weights)) = &self.weights else {
            return sizes.iter().zip(v).map(|(&n, &k)| choose(n, k)).product::<f64>()
                / choose(self.all, self.count);
        };
        let all = prized(weights, *prizes, |_, _| 1.0);
        if self.prizes {
            let w: f64 = weights
                .iter()
                .zip(v)
                .map(|(w, &k)| w.get(k as usize).copied().unwrap_or(0.0))
                .product();
            return w / all;
        }
        let ways = prized(weights, *prizes, |c, k| choose(sizes[c].saturating_sub(k), v[c]));
        ways / all / choose(self.all - prizes, self.count)
    }

    /// Each part's goal cards still short after the draw.
    fn short(&self, v: &[u32]) -> Vec<u32> {
        self.parts
            .iter()
            .map(|part| part.missing().saturating_sub(Self::of(v, &part.classes)))
            .collect()
    }

    /// Whether a count vector is covered: the sure searches in the hand matched to the goal
    /// cards short, cheapest first, and their costs fit by count.
    fn covered(&self, v: &[u32]) -> bool {
        let short = self.short(v);
        for (part, &k) in self.parts.iter().zip(&short) {
            if k > 0 && part.pool - Self::of(v, &part.classes) < k {
                return false;
            }
        }
        let needed: u32 = short.iter().sum();
        // Each search card a unit, cheapest first; each short goal card a slot.
        let mut units: Vec<&Sure> = Vec::new();
        for sure in &self.sures {
            let n = (Self::of(v, &sure.classes) + sure.in_hand).min(needed);
            units.extend(std::iter::repeat_n(sure, n as usize));
        }
        units.sort_by_key(|sure| sure.cost);
        let slots: Vec<usize> = short
            .iter()
            .enumerate()
            .flat_map(|(part, &k)| std::iter::repeat_n(part, k as usize))
            .collect();
        let mut owner: Vec<Option<usize>> = vec![None; slots.len()];
        let mut cost = 0;
        let mut matched = 0;
        for (u, sure) in units.iter().enumerate() {
            let mut seen = vec![false; slots.len()];
            if augment(u, &units, &slots, &mut owner, &mut seen) {
                matched += 1;
                cost += sure.cost;
            }
        }
        if matched < needed {
            return false;
        }
        let kept: u32 = self
            .parts
            .iter()
            .zip(&short)
            .map(|(part, &k)| part.at_least - k.min(part.at_least))
            .sum();
        self.hand >= kept + needed + cost
    }

    /// Whether a group that isn't covered is worth its example's value (above): harmless
    /// cards are read only by count, at most one draw may still come, and, if one may, each
    /// card in the hand or Pokémon in play that can search the deck finds a goal card still
    /// short with a copy in the deck.
    fn harmless_cant_matter(&self, v: &[u32]) -> bool {
        if !self.unread || self.draws_left > 1 {
            return false;
        }
        if self.draws_left == 0 {
            return true;
        }
        let short = self.short(v);
        let finds_short = |finds: &[usize]| {
            finds.iter().any(|&k| {
                let part = &self.parts[k];
                short[k] > 0 && part.pool > Self::of(v, &part.classes)
            })
        };
        let in_hand = self
            .tracked
            .iter()
            .enumerate()
            .filter(|(c, class)| v[*c] + class.in_hand > 0);
        in_hand
            .filter_map(|(_, class)| class.searches.as_deref())
            .chain(self.in_play_searches.iter().map(Vec::as_slice))
            .all(finds_short)
    }

    /// A group's example hand: its vector with the fewest goal cards and sure searches, then
    /// the cheapest searches (the hand likeliest to have a sure line; the count check, not
    /// the example, answers for the dearer hands of the group), each class's cards its first
    /// prints, the harmless cards from the first classes.
    pub(super) fn example(&self, group: &Group) -> Outcome {
        let order = |v: &Vec<u32>| -> (u32, u32) {
            let sure_outs = self
                .parts
                .iter()
                .map(|p| Self::of(v, &p.classes))
                .chain(self.sures.iter().map(|x| Self::of(v, &x.classes)))
                .sum();
            let cost = self
                .tracked
                .iter()
                .zip(v.iter())
                .map(|(class, &k)| class.cost * k)
                .sum();
            (sure_outs, cost)
        };
        let v = group
            .vectors
            .iter()
            .min_by_key(|v| order(v))
            .expect("a group has a vector");
        let mut prints = Vec::new();
        for (class, &k) in self.tracked.iter().zip(v.iter()) {
            prints.extend(class_cards(class, k));
        }
        let left = v[self.tracked.len()];
        for (class, take) in self.harmless.iter().zip(self.harmless_split(left)) {
            prints.extend(class_cards(class, take));
        }
        Outcome::Cards(prints)
    }

    /// The harmless cards' counts by class, from the first classes, each a count its weights
    /// allow (a listed print's from the knowledge walk; any count up to the size otherwise).
    fn harmless_split(&self, total: u32) -> Vec<u32> {
        let allowed = |c: usize, k: u32| {
            k <= self.harmless[c].size
                && self
                    .harmless_weights
                    .get(c)
                    .and_then(Option::as_ref)
                    .is_none_or(|w| w.get(k as usize).is_some_and(|&w| w > 0.0))
        };
        let n = self.harmless.len();
        let t = total as usize;
        // fits[c][k]: the classes from c on can take k cards.
        let mut fits = vec![vec![false; t + 1]; n + 1];
        fits[n][0] = true;
        for c in (0..n).rev() {
            for k in 0..=t {
                fits[c][k] = (0..=k).any(|j| allowed(c, j as u32) && fits[c + 1][k - j]);
            }
        }
        let mut left = t;
        let mut out = Vec::with_capacity(n);
        for c in 0..n {
            let take = (0..=left)
                .rev()
                .find(|&j| allowed(c, j as u32) && fits[c + 1][left - j])
                .unwrap_or(0);
            left -= take;
            out.push(take as u32);
        }
        out
    }

    /// A group's name by its outs (owner, 2026-12-04); a `Prizes` group's by the goal cards it
    /// leaves in the deck (M6a 09). A draw group's: the goal cards drawn (each part at most
    /// what it is short), the searches by the goal parts they find (at most the cards short),
    /// the other outs, and each card an out needs as drawn or not; tracked cards that are no
    /// out are left out. Groups with the same name and odds are shown as one (`rules.rs`).
    pub(super) fn name(&self, group: &Group) -> Vec<GroupCards> {
        let v = &group.vectors[0];
        let short: u32 = self.parts.iter().map(Part::missing).sum();
        let prints = |classes: &[usize]| -> Vec<Print> {
            let mut out: Vec<Print> = Vec::new();
            for &c in classes {
                for (print, _) in &self.tracked[c].prints {
                    if !out.contains(print) {
                        out.push(print.clone());
                    }
                }
            }
            out
        };
        let part_classes = |parts: &[usize]| -> Vec<usize> {
            parts
                .iter()
                .flat_map(|&p| self.parts[p].classes.iter().copied())
                .collect()
        };
        let mut name: Vec<GroupCards> = Vec::new();
        let mut push = |count: u32, prints: Vec<Print>, search: bool| {
            if count == 0 {
                return;
            }
            match name.iter_mut().find(|g| g.prints == prints && g.search == search) {
                Some(g) => g.count += count,
                None => name.push(GroupCards {
                    count,
                    prints,
                    search,
                    one_of: false,
                    thinnable: false,
                }),
            }
        };
        // A `Prizes` group: each part's copies left in the deck, up to what it is short (what
        // a search can still find).
        if self.prizes {
            for part in &self.parts {
                let left = part.pool - Self::of(v, &part.classes);
                push(left.min(part.missing()), prints(&part.classes), false);
            }
            return name;
        }
        // A covered group's vectors share its key, not every count: read the key there.
        let count = |c: usize| v[c];
        for (k, part) in self.parts.iter().enumerate() {
            let drawn = if group.covered {
                group.key[k]
            } else {
                Self::of(v, &part.classes).min(part.missing())
            };
            push(drawn, prints(&part.classes), false);
        }
        if group.covered {
            for (sure, &n) in self.sures.iter().zip(&group.key[self.parts.len()..]) {
                push(n, prints(&part_classes(&sure.finds)), true);
            }
        }
        let mut searches: Vec<(Vec<usize>, u32)> = Vec::new();
        for (c, class) in self.tracked.iter().enumerate() {
            let n = count(c);
            match &class.role {
                Role::Search(finds) if !group.covered => {
                    match searches.iter_mut().find(|(f, _)| f == finds) {
                        Some((_, k)) => *k += n,
                        None => searches.push((finds.clone(), n)),
                    }
                }
                Role::Out if !group.covered => push(n, prints(&[c]), false),
                Role::Requirement if !group.covered => push(n.min(1), prints(&[c]), false),
                _ => {}
            }
        }
        for (finds, n) in searches {
            push(n.min(short), prints(&part_classes(&finds)), true);
        }
        // A thinnable class the group kept apart, drawn (#81): "No outs, Hariyama drawn".
        if !group.covered {
            for (c, class) in self.tracked.iter().enumerate() {
                let k = group.key[c];
                if class.role == Role::Thinnable && k != ENOUGH && k > 0 {
                    name.push(GroupCards {
                        count: k,
                        prints: prints(&[c]),
                        search: false,
                        one_of: false,
                        thinnable: true,
                    });
                }
            }
        }
        name
    }

    /// The prints of a group's example hand that its name counts (`name`): a covered group's
    /// goal cards and sure searches, otherwise the goal cards, searches and outs
    /// drawn. In the hand's order, each once.
    pub(super) fn named(&self, group: &Group, example: &Outcome) -> Vec<Print> {
        let Outcome::Cards(hand) = example else {
            return Vec::new();
        };
        // A `Prizes` group is named by what it leaves in the deck, not by its example's cards.
        if self.prizes {
            return Vec::new();
        }
        let mut counted: Vec<usize> = Vec::new();
        if group.covered {
            for (k, part) in self.parts.iter().enumerate() {
                if group.key[k] > 0 {
                    counted.extend(&part.classes);
                }
            }
            for (sure, &n) in self.sures.iter().zip(&group.key[self.parts.len()..]) {
                if n > 0 {
                    counted.extend(&sure.classes);
                }
            }
        } else {
            counted.extend(
                self.tracked
                    .iter()
                    .enumerate()
                    .filter(|(c, class)| match class.role {
                        Role::Other => false,
                        Role::Thinnable => group.key[*c] != ENOUGH,
                        _ => true,
                    })
                    .map(|(c, _)| c),
            );
        }
        let mut named: Vec<Print> = Vec::new();
        for print in hand {
            let in_counted = counted
                .iter()
                .any(|&c| self.tracked[c].prints.iter().any(|(p, _)| p == print));
            if in_counted && !named.contains(print) {
                named.push(print.clone());
            }
        }
        named
    }

    /// The hands of a count vector, one per set of classes, each with its chance.
    fn hands(&self, v: &[u32]) -> Vec<(Outcome, f64)> {
        let tracked: Vec<Print> = self
            .tracked
            .iter()
            .zip(v.iter())
            .flat_map(|(class, &k)| class_cards(class, k))
            .collect();
        let ways: f64 = self
            .tracked
            .iter()
            .zip(v.iter())
            .map(|(class, &k)| choose(class.size, k))
            .product();
        let mut out = Vec::new();
        let mut taken = vec![0u32; self.harmless.len()];
        self.harmless_sets(0, v[self.tracked.len()], &mut taken, &mut |taken| {
            let mut prints = tracked.clone();
            let mut chance = ways / choose(self.all, self.count);
            for (class, &k) in self.harmless.iter().zip(taken) {
                prints.extend(class_cards(class, k));
                chance *= choose(class.size, k);
            }
            out.push((Outcome::Cards(prints), chance));
        });
        out
    }

    fn harmless_sets(&self, c: usize, left: u32, taken: &mut Vec<u32>, f: &mut dyn FnMut(&[u32])) {
        if c == self.harmless.len() {
            if left == 0 {
                f(taken);
            }
            return;
        }
        let later: u32 = self.harmless[c + 1..].iter().map(|class| class.size).sum();
        for k in (0..=left.min(self.harmless[c].size)).rev() {
            if left - k > later {
                break;
            }
            taken[c] = k;
            self.harmless_sets(c + 1, left - k, taken, f);
        }
        taken[c] = 0;
    }

    /// Whether a covered group's sure line, found at its example `s` (just after the draw),
    /// reads only the group's counts (above).
    fn line_reads_counts(&self, s: &Session, line: &[Step], key: &[u32]) -> bool {
        let mut s = s.clone();
        let player = match s.pause() {
            Pause::Commands(player) => *player,
            _ => return false,
        };
        let entry = |print: &str| self.part_of.iter().find(|(p, _, _)| p == print);
        let mut played = vec![0u32; self.sures.len()];
        let mut picked = vec![0u32; self.parts.len()];
        let mut discarded = 0u32;
        for step in line {
            let done = match step {
                Step::Command(command) => {
                    let Command::PlayCard { card } = command else {
                        return false;
                    };
                    let Some(k) = s
                        .state()
                        .print_of(*card)
                        .and_then(entry)
                        .and_then(|(_, _, sure)| *sure)
                    else {
                        return false;
                    };
                    played[k] += 1;
                    if played[k] > key[self.parts.len() + k] + self.sures[k].in_hand {
                        return false;
                    }
                    s.submit(command.clone()).is_ok()
                }
                Step::Picks { choice, picks } => {
                    if choice.player != player {
                        return false;
                    }
                    match choice.kind {
                        ChoiceKind::Search => {
                            if choice.min != 0 || picks.len() != 1 {
                                return false;
                            }
                            for pick in picks {
                                let Pick::Print(print) = pick else {
                                    return false;
                                };
                                let Some(k) = entry(print).and_then(|(_, part, _)| *part) else {
                                    return false;
                                };
                                picked[k] += 1;
                            }
                        }
                        ChoiceKind::Discard => discarded += picks.len() as u32,
                        _ => return false,
                    }
                    s.answer(picks).is_ok()
                }
            };
            if !done {
                return false;
            }
        }
        let searches: u32 = played.iter().sum();
        if picked.iter().sum::<u32>() != searches {
            return false;
        }
        let mut kept = 0;
        for (part, (&got, &drawn)) in self.parts.iter().zip(picked.iter().zip(key)) {
            if got > 0 && (drawn >= part.missing() || got > part.pool - drawn) {
                return false;
            }
            if part.in_hand + drawn + got < part.at_least {
                return false;
            }
            kept += part.at_least.saturating_sub(got);
        }
        // A hand of the group may play the dearest search of each kind.
        let costs: u32 = self.sures.iter().zip(&played).map(|(x, &n)| x.cost * n).sum();
        self.hand >= kept + searches + discarded.max(costs)
    }
}

/// The classes' weights (`Draw::weights`), when prints were seen going back into the deck
/// before the first search, and each harmless class's own when it is a listed print. A class
/// weighed by the engine is one print, with its weights; every other class's prints are even,
/// k of n prized weighing C(n, k). The harmless cards' together: the product of their weight
/// polynomials, the listed prints' (only in the `Prizes` chance) and C(the rest's count, k)
/// (Vandermonde: the even prints' binomials convolve to it).
type Weights = ((u32, Vec<Vec<f64>>), Vec<Option<Vec<f64>>>);
fn weights(chance: &Chance, tracked: &[Class], harmless: &[Class]) -> Option<Weights> {
    let unknown = chance.unknown.as_ref().filter(|u| !u.weights.0.is_empty())?;
    let p = unknown.prizes;
    let even = |n: u32| (0..=p).map(|k| choose(n, k)).collect::<Vec<f64>>();
    let listed = |class: &Class| -> Option<Vec<f64>> {
        let (_, w) = class
            .prints
            .iter()
            .find_map(|(print, _)| unknown.weights.0.iter().find(|(p, _)| p == print))?;
        Some(
            (0..=p)
                .map(|k| match k <= class.size {
                    true => w.get(k as usize).copied().unwrap_or(0.0),
                    false => 0.0,
                })
                .collect(),
        )
    };
    let mut out: Vec<Vec<f64>> = tracked
        .iter()
        .map(|class| listed(class).unwrap_or_else(|| even(class.size)))
        .collect();
    let own: Vec<Option<Vec<f64>>> = harmless.iter().map(listed).collect();
    let rest: u32 = harmless
        .iter()
        .zip(&own)
        .filter(|(_, w)| w.is_none())
        .map(|(c, _)| c.size)
        .sum();
    let together = own.iter().flatten().fold(even(rest), |acc, w| {
        let mut product = vec![0.0; acc.len()];
        for (i, &a) in acc.iter().enumerate() {
            for (j, &b) in w.iter().enumerate().take(acc.len() - i) {
                product[i + j] += a * b;
            }
        }
        product
    });
    out.push(together);
    Some(((p, out), own))
}

/// The splits of `prizes` prized cards over the classes, each weighing the product of its
/// classes' weights times `f(class, k prized)`, summed: the coefficient of x^prizes in a
/// product of polynomials.
fn prized(weights: &[Vec<f64>], prizes: u32, f: impl Fn(usize, u32) -> f64) -> f64 {
    let top = prizes as usize;
    let mut sum = vec![0.0; top + 1];
    sum[0] = 1.0;
    for (c, w) in weights.iter().enumerate() {
        let mut next = vec![0.0; top + 1];
        for (k, &wk) in w.iter().enumerate().take(top + 1).filter(|(_, w)| **w > 0.0) {
            let term = wk * f(c, k as u32);
            if term == 0.0 {
                continue;
            }
            for j in 0..=top - k {
                next[j + k] += sum[j] * term;
            }
        }
        sum = next;
    }
    sum[top]
}

/// `k` cards of a class: its first prints.
fn class_cards(class: &Class, k: u32) -> Vec<Print> {
    let mut k = k;
    let mut out = Vec::new();
    for (print, n) in &class.prints {
        let take = k.min(*n);
        out.extend(std::iter::repeat_n(print.clone(), take as usize));
        k -= take;
    }
    out
}

/// Every count vector over kinds of these sizes adding up to `left`.
fn vectors_of(sizes: &[u32], i: usize, left: u32, v: &mut Vec<u32>, out: &mut Vec<Vec<u32>>) {
    if i == sizes.len() {
        if left == 0 {
            out.push(v.clone());
        }
        return;
    }
    let rest: u32 = sizes[i + 1..].iter().sum();
    for k in 0..=sizes[i].min(left) {
        if left - k > rest {
            continue;
        }
        v[i] = k;
        vectors_of(sizes, i + 1, left - k, v, out);
    }
    v[i] = 0;
}

/// Kuhn's augmenting path: unit `u` takes a slot of a part it finds, moving others along.
fn augment(
    u: usize,
    units: &[&Sure],
    slots: &[usize],
    owner: &mut [Option<usize>],
    seen: &mut [bool],
) -> bool {
    for (j, &part) in slots.iter().enumerate() {
        if seen[j] || !units[u].finds.contains(&part) {
            continue;
        }
        seen[j] = true;
        if owner[j].is_none_or(|w| augment(w, units, slots, owner, seen)) {
            owner[j] = Some(u);
            return true;
        }
    }
    false
}

/// The goal's parts, for a goal that reads only the hand by "at least" counts: an In hand
/// part, or an And of them.
fn hand_parts(goal: &Goal) -> Option<Vec<Need<'_>>> {
    #[allow(unreachable_patterns)]
    match goal {
        Goal::InHand { cards, at_least } => Some(vec![Need {
            cards,
            count: *at_least,
        }]),
        Goal::And { parts } => {
            let mut out = Vec::new();
            for part in parts {
                out.extend(hand_parts(part)?);
            }
            Some(out)
        }
        _ => None,
    }
}

/// A sure search's discard cost and filter: an Item whose whole effect is "search your deck
/// for up to 1 card, put it into your hand, then shuffle", with no condition and no cost but
/// discarding cards of any kind from the hand.
fn sure_search(card: &Card) -> Option<(u32, &'static Filter)> {
    let CardEffect::Item(script) = &cards::of(&card.id)?.effect else {
        return None;
    };
    if !script.conditions.is_empty() {
        return None;
    }
    let mut cost = 0;
    for effect in &script.costs {
        match effect {
            Effect::Discard {
                from: Zone::Hand,
                count,
                filter,
            } if filter.is_any() && count.least(false) == count.max => cost += count.least(false),
            _ => return None,
        }
    }
    match script.steps.as_slice() {
        [
            Effect::Search {
                from: Zone::Deck,
                filter,
                count,
                to: Zone::Hand,
                ..
            },
            rest @ ..,
        ] if count.up_to && count.max == 1 && rest.iter().all(|e| *e == Effect::ShuffleDeck) => {
            Some((cost, filter))
        }
        _ => None,
    }
}

/// The filters of a script's searches of the deck, if it has any.
fn deck_search_filters(script: &Script) -> Option<Vec<&Filter>> {
    let out: Vec<&Filter> = facts::of_script(script)
        .filter_map(|f| {
            f.search
                .filter(|search| search.from == Zone::Deck)
                .map(|search| search.filter)
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// The goal parts with a print in the pool that one of the filters passes.
fn finds_parts(
    filters: &[&Filter],
    pool: &[&(Print, u32)],
    cards: &Cards,
    part_of: &dyn Fn(&str, &Card) -> Option<usize>,
) -> Vec<usize> {
    let mut found: Vec<usize> = pool
        .iter()
        .filter_map(|(print, _)| {
            let card = cards.of_print(print)?;
            let part = part_of(print, card)?;
            filters.iter().any(|f| f.passes(card)).then_some(part)
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether a script draws, by a kind the line rules play.
fn draws(script: &Script) -> bool {
    facts::of_script(script).any(|f| f.draws && f.classified)
}
