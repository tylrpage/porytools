//! Card effects ([ADR 0002](../../docs/adr/0002-card-effects-as-rust.md), `docs/engine.md`,
//! "Card files"): one file per card under `<set>/`, named after the card and keyed by its
//! display print (`id` in `cards.json`), holding the effect in the `card!` DSL and the
//! card's tests. The DSL's words are in `dsl.rs`; they build plain-data engine steps.

/// One card's effect. Expands to `def()`, which this module's registry lists:
///
/// ```ignore
/// card! {
///     name: "Poké Pad",
///     print: "30C-126",
///     review: Draft,
///     item: search(Deck, pokemon().without_rule_box(), up_to(1), Hand)
///         .reveal()
///         .then(shuffle_deck()),
/// }
/// ```
///
/// A Supporter's effect is `supporter: …` instead of `item: …`. A Pokémon's card file gives
/// its Ability as `ability: …` (an `Ability`, e.g. `once_per_turn(script)`), then each attack
/// with text by its printed name, `attack "Poison Jab": …` (a `Script`); its printed damage
/// is placed first, then the script runs. A Special Energy's card file gives what it provides
/// as `energy: provides(Colorless)` (a `Provides`, `docs/engine.md`, "Provides"), then its
/// attach trigger, if any, as `when_attached_from_hand: …` (an `AttachTrigger`: a script, or
/// `onto(filter, script)`). A Tool's or Special Energy's "If the Pokémon this card is attached
/// to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if
/// this Pokémon is Knocked Out), …" is `when_damaged_by_an_attack: …` after its other lines (a
/// `DamagedTrigger`: a script, or `if_holder(filter, script)`); a Tool with only that writes
/// `tool: []`.
macro_rules! card {
    (@continuous) => { Vec::<$crate::engine::ContinuousEffect>::new() };
    (@continuous $continuous:expr) => {
        ::core::convert::Into::<Vec<$crate::engine::ContinuousEffect>>::into($continuous)
    };
    (@def $name:literal, $print:literal, $review:ident, $effect:expr, $continuous:expr) => {
        card!(@def $name, $print, $review, $effect, $continuous, None);
    };
    (@def $name:literal, $print:literal, $review:ident, $effect:expr, $continuous:expr, $damaged:expr) => {
        card!(@def $name, $print, $review, $effect, $continuous, $damaged, None);
    };
    (@def $name:literal, $print:literal, $review:ident, $effect:expr, $continuous:expr, $damaged:expr, $stadium_use:expr) => {
        pub(crate) fn def() -> $crate::cards::CardDef {
            #[allow(unused_imports)]
            use $crate::cards::dsl::*;
            $crate::cards::CardDef {
                name: $name,
                print: $print,
                review: $crate::cards::Review::$review,
                effect: $effect,
                continuous: $continuous,
                when_damaged: $damaged,
                stadium_use: $stadium_use,
            }
        }
    };
    (@script $name:literal, $print:literal, $review:ident, $kind:ident, $script:expr) => {
        card!(@def $name, $print, $review,
            $crate::cards::CardEffect::$kind(::core::convert::Into::into($script)), Vec::new());
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        item: $script:expr $(,)?
    ) => {
        card!(@script $name, $print, $review, Item, $script);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        supporter: $script:expr $(,)?
    ) => {
        card!(@script $name, $print, $review, Supporter, $script);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        energy: $provides:expr
        $(, when_attached_from_hand: $trigger:expr)?
        $(, continuous: $continuous:expr)?
        $(, when_damaged_by_an_attack: $damaged:expr)? $(,)?
    ) => {
        card!(@def $name, $print, $review,
            $crate::cards::CardEffect::Energy($crate::cards::EnergyEffect {
                on_attach: None$(.or(Some(::core::convert::Into::into($trigger))))?,
                ..::core::convert::Into::into($provides)
            }),
            $crate::cards::sourced($crate::engine::continuous::Source::Attached, card!(@continuous $($continuous)?)),
            None$(.or(Some(::core::convert::Into::into($damaged))))?);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        tool: $continuous:expr
        $(, when_damaged_by_an_attack: $damaged:expr)? $(,)?
    ) => {
        card!(@def $name, $print, $review, $crate::cards::CardEffect::Tool,
            $crate::cards::sourced($crate::engine::continuous::Source::Attached, $continuous),
            None$(.or(Some(::core::convert::Into::into($damaged))))?);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        stadium: $continuous:expr
        $(, once_during_each_players_turn: $stadium_use:expr)? $(,)?
    ) => {
        card!(@def $name, $print, $review, $crate::cards::CardEffect::Stadium,
            $crate::cards::sourced($crate::engine::continuous::Source::Stadium, $continuous),
            None,
            None$(.or(Some(::core::convert::Into::<$crate::cards::Script>::into($stadium_use))))?);
    };
    (
        name: $name:literal,
        print: $print:literal,
        review: $review:ident,
        $(ability: $ability:expr,)?
        $(continuous: $continuous:expr,)?
        $(attack $attack:literal: $script:expr),* $(,)?
    ) => {
        pub(crate) fn def() -> $crate::cards::CardDef {
            #[allow(unused_imports)]
            use $crate::cards::dsl::*;
            let ability: Option<$crate::cards::Ability> =
                None$(.or(Some(::core::convert::Into::into($ability))))?;
            $crate::cards::CardDef {
                name: $name,
                print: $print,
                review: $crate::cards::Review::$review,
                effect: $crate::cards::CardEffect::Pokemon($crate::cards::PokemonEffect {
                    ability,
                    attacks: vec![$(($attack, ::core::convert::Into::into($script))),*],
                }),
                continuous: $crate::cards::sourced(
                    $crate::engine::continuous::Source::Ability,
                    card!(@continuous $($continuous)?),
                ),
                when_damaged: None,
                stadium_use: None,
            }
        }
    };
}

pub mod dsl;
mod generated;
pub mod support;
#[cfg(test)]
mod test_only;
#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod unsupported;

mod asc;
mod cri;
mod dri;
mod jtg;
mod meg;
mod pbl;
mod pfl;
mod por;
mod pre;
#[path = "30c/mod.rs"]
mod set_30c;
mod sfa;
mod ssp;
mod tef;
mod twm;
mod wht;

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::{Card, Cards, Damage, Kind};
use crate::engine::Type;
use std::sync::OnceLock;

pub use dsl::{Ability, AttachTrigger, DamagedTrigger, Script};

/// Every card file.
const ALL: &[fn() -> CardDef] = &[
    asc::air_balloon::def,
    asc::boss_s_orders::def,
    asc::buddy_buddy_poffin::def,
    asc::fighting_gong::def,
    set_30c::exeggcute::def,
    set_30c::poke_pad::def,
    set_30c::switch::def,
    set_30c::ultra_ball::def,
    asc::lillies_determination::def,
    asc::lunatone::def,
    asc::mega_lucario_ex::def,
    asc::night_stretcher::def,
    asc::nighttime_mine::def,
    asc::psyduck::def,
    asc::riolu::def,
    asc::solrock::def,
    asc::tool_scrapper::def,
    cri::special_red_card::def,
    dri::cynthia_s_power_weight::def,
    dri::sacred_ash::def,
    jtg::dunsparce::def,
    jtg::lillies_pearl::def,
    jtg::spiky_energy::def,
    meg::abra::def,
    meg::alakazam::def,
    meg::energy_switch::def,
    meg::hariyama::def,
    meg::kadabra::def,
    meg::mega_kangaskhan_ex::def,
    meg::rare_candy::def,
    meg::strange_timepiece::def,
    meg::surfing_beach::def,
    pbl::gwynn::def,
    pfl::wondrous_patch::def,
    pfl::dawn::def,
    pfl::gligar::def,
    pfl::punk_helmet::def,
    pre::dudunsparce::def,
    pre::festival_grounds::def,
    pre::flutter_mane::def,
    pre::kieran::def,
    pre::briar::def,
    pre::riolu::def,
    pre::seaking::def,
    sfa::genesect::def,
    sfa::pecharunt_ex::def,
    por::growing_grass_energy::def,
    por::judge::def,
    por::meowth_ex::def,
    por::telepathic_psychic_energy::def,
    ssp::enriching_energy::def,
    ssp::fuecoco::def,
    ssp::latias_ex::def,
    ssp::lively_stadium::def,
    ssp::precious_trolley::def,
    tef::ancient_booster_energy_capsule::def,
    tef::hero_s_cape::def,
    tef::mist_energy::def,
    tef::morty_s_conviction::def,
    tef::mr_mime::def,
    tef::zeraora::def,
    twm::lucky_helmet::def,
    wht::brave_bangle::def,
    wht::hilda::def,
];

/// A card file's effect, keyed by the card's display print.
#[derive(Clone, Debug, PartialEq)]
pub struct CardDef {
    pub name: &'static str,
    pub print: &'static str,
    pub review: Review,
    pub effect: CardEffect,
    /// Its continuous effects, modifiers and restrictions (`docs/engine.md`, "Continuous
    /// effects"), each with its source.
    pub continuous: Vec<crate::engine::ContinuousEffect>,
    /// A Tool's or Special Energy's "is damaged by an attack" trigger (`docs/engine.md`,
    /// "Triggers"), if it has one.
    pub when_damaged: Option<DamagedTrigger>,
    /// A Stadium's "Once during each player's turn, that player may …": the script a player
    /// runs by using the Stadium in play (`useStadium`, `docs/engine.md`, "Using a Stadium").
    pub stadium_use: Option<Script>,
}

/// The continuous effects with their source, from where the card file declares them: one
/// marked as its attack's own (`Source::Attack`) keeps that.
pub fn sourced(
    source: crate::engine::continuous::Source,
    effects: impl Into<Vec<crate::engine::ContinuousEffect>>,
) -> Vec<crate::engine::ContinuousEffect> {
    let mut effects = effects.into();
    for e in &mut effects {
        if !matches!(e.source, crate::engine::continuous::Source::Attack(_)) {
            e.source = source;
        }
    }
    effects
}

/// Whether the owner has checked the card's effect (`docs/engine.md`, "Status").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Review {
    Verified,
    /// Live, but not yet reviewed by the owner.
    Draft,
}

/// Whether porytools models the card's effect (support), and if so whether that's been
/// checked (review): `docs/engine.md`, "Status: support and review".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Supported(Review),
    /// Treated as blank (`docs/engine.md`, "Unsupported cards").
    Unsupported,
}

/// One card's support and review as the site reads it: `{ "review": … }` when supported, else
/// `{ "unsupported": [the parts without an effect] }`, which is empty when the whole card is
/// blank (a Trainer, a Special Energy).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardSupport {
    Review(Review),
    Unsupported(Vec<String>),
}

/// The site's card support data (`web/public/data/card-support.json`): every card in
/// `cards.json`, by display print.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CardSupportData {
    pub version: u32,
    pub cards: BTreeMap<String, CardSupport>,
}

/// Bump when the shape of the card support data changes.
pub const SUPPORT_DATA_VERSION: u32 = 1;

/// The card support data for every card.
pub fn support_data(cards: &Cards) -> CardSupportData {
    let entry = |card: &Card| match status(card) {
        Status::Supported(review) => CardSupport::Review(review),
        Status::Unsupported => {
            CardSupport::Unsupported(unsupported_parts(card).into_iter().map(String::from).collect())
        }
    };
    CardSupportData {
        version: SUPPORT_DATA_VERSION,
        cards: cards.iter().map(|c| (c.id.clone(), entry(c))).collect(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardEffect {
    /// An Item: played from the hand, its script runs, then it goes to the discard pile.
    Item(Script),
    /// A Supporter: as an Item, but one per turn and not on the first player's turn 1.
    Supporter(Script),
    /// A Pokémon's Ability and the effects of its attacks with text.
    Pokemon(PokemonEffect),
    /// A Special Energy: what it provides while attached.
    Energy(EnergyEffect),
    /// A Pokémon Tool: its effect is its continuous effects (`CardDef::continuous`).
    Tool,
    /// A Stadium: its effect is its continuous effects (`CardDef::continuous`).
    Stadium,
}

/// What a Special Energy's card file says it provides: the last entry whose condition holds
/// for the Pokémon it's attached to (a later entry is the more specific, "If this card is
/// attached to a Basic Pokémon, this card provides every type…"); none, nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct EnergyEffect {
    pub provides: Vec<Provides>,
    /// "When you attach this card from your hand to a Pokémon": its attach trigger
    /// (`docs/engine.md`, "Attach trigger").
    pub on_attach: Option<AttachTrigger>,
}

impl From<Vec<Provides>> for EnergyEffect {
    fn from(provides: Vec<Provides>) -> Self {
        EnergyEffect {
            provides,
            on_attach: None,
        }
    }
}

impl From<Provides> for EnergyEffect {
    fn from(provides: Provides) -> Self {
        EnergyEffect {
            provides: vec![provides],
            on_attach: None,
        }
    }
}

/// The script of the card's attach trigger, if its card file has one: what attaching it from
/// the hand may run (whether it fires also depends on the Pokémon, `AttachTrigger::onto`).
pub fn attach_script(card: &Card) -> Option<&'static Script> {
    match &of(&card.id)?.effect {
        CardEffect::Energy(effect) => effect.on_attach.as_ref().map(|t| &t.script),
        _ => None,
    }
}

/// One "it provides …" of a card file (`dsl::provides`): its units, and the condition on the
/// Pokémon it's attached to (its top card), if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Provides {
    pub units: Vec<Unit>,
    pub when: Option<crate::engine::Filter>,
}

/// One unit of Energy an attached Energy card provides: the types it can pay
/// (`docs/engine.md`, "Provides"). A Colorless unit pays only {C}; any unit pays {C}.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit(pub Vec<Type>);

impl Unit {
    /// Whether this unit can pay a cost symbol, as `cards.json` names it.
    pub fn pays(&self, symbol: &str) -> bool {
        symbol == Type::Colorless.name() || self.counts_for(symbol)
    }

    /// Whether this unit counts as Energy of the type (named as in `cards.json`): a Colorless
    /// unit counts for no type.
    pub fn counts_for(&self, ty: &str) -> bool {
        ty != Type::Colorless.name() && self.0.iter().any(|t| t.name() == ty)
    }
}

/// What a Pokémon's card file gives it (`docs/engine.md`, "Effect kinds").
#[derive(Clone, Debug, PartialEq)]
pub struct PokemonEffect {
    /// Its Ability: activated (a command while it's in play) or triggered.
    pub ability: Option<Ability>,
    /// Its attacks' effects, by the attack's printed name. Attacks with no text need none.
    pub attacks: Vec<(&'static str, Script)>,
}

impl CardEffect {
    /// A Trainer's script.
    pub fn script(&self) -> Option<&Script> {
        match self {
            CardEffect::Item(script) | CardEffect::Supporter(script) => Some(script),
            CardEffect::Pokemon(_) | CardEffect::Energy(_) | CardEffect::Tool | CardEffect::Stadium => None,
        }
    }
}

/// The effect of the card with this display print, if it has a card file.
pub fn of(print: &str) -> Option<&'static CardDef> {
    static DEFS: OnceLock<HashMap<&'static str, CardDef>> = OnceLock::new();
    #[cfg(test)]
    let all = ALL.iter().chain(test_only::ALL);
    #[cfg(not(test))]
    let all = ALL.iter();
    DEFS.get_or_init(|| all.map(|def| def()).map(|d| (d.print, d)).collect())
        .get(print)
}

/// The effect of the attack at `position` on this card, if the engine can run it: its card
/// file's script for that attack (by name), else none for an attack with no text (vanilla),
/// else the template its text matches exactly. Damage other than a flat number ("20×",
/// "20+", "150-") needs a card file whose script works it out (`damage_for_each`).
pub fn attack_script(card: &Card, position: usize) -> Option<Cow<'static, Script>> {
    let attack = card.attacks.get(position)?;
    let flat = matches!(attack.damage, None | Some(Damage::Flat(_)));
    let file = match of(&card.id).map(|def| &def.effect) {
        Some(CardEffect::Pokemon(pokemon)) => pokemon
            .attacks
            .iter()
            .find(|(name, _)| *name == attack.name)
            .map(|(_, script)| script),
        _ => None,
    };
    if let Some(script) = file {
        // Damage other than a flat number needs the text's `damage_for_each`, and only it.
        let worked_out = script
            .steps
            .iter()
            .any(|e| matches!(e, crate::engine::Effect::AttackDamage { .. }));
        return (flat != worked_out).then_some(Cow::Borrowed(script));
    }
    if !flat {
        return None;
    }
    if attack.text.is_empty() {
        return Some(Cow::Owned(Script::default()));
    }
    generated::attack_template(&attack.text).map(Cow::Owned)
}

/// What an Energy card provides while attached to a Pokémon whose top card is `holder`
/// (`docs/engine.md`, "Provides"): a Basic Energy one unit of its type, a Special Energy what
/// its card file says (none: nothing). Never stored.
pub fn energy_provided(card: &Card, holder: &Card) -> Vec<Unit> {
    if card.kind != Kind::Energy {
        return Vec::new();
    }
    if card.basic {
        return basic_unit(card).into_iter().collect();
    }
    match of(&card.id).map(|def| &def.effect) {
        Some(CardEffect::Energy(effect)) => effect
            .provides
            .iter()
            .rev()
            .find(|p| p.when.as_ref().is_none_or(|f| f.passes(holder)))
            .map(|p| p.units.clone())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The most an Energy card may provide wherever it's attached, for estimates that must not
/// fall short (the ceiling, which cards a goal names): its largest entry's count of units,
/// each unit able to pay every type any of its entries names.
pub fn energy_may_provide(card: &Card) -> Vec<Unit> {
    if card.kind != Kind::Energy {
        return Vec::new();
    }
    if card.basic {
        return basic_unit(card).into_iter().collect();
    }
    let Some(CardEffect::Energy(effect)) = of(&card.id).map(|def| &def.effect) else {
        return Vec::new();
    };
    let most = effect.provides.iter().map(|p| p.units.len()).max().unwrap_or(0);
    let mut types: Vec<Type> = Vec::new();
    for t in effect.provides.iter().flat_map(|p| &p.units).flat_map(|u| &u.0) {
        if !types.contains(t) {
            types.push(*t);
        }
    }
    vec![Unit(types); most]
}

/// The type `cards.json` names so ("Fighting").
pub fn type_named(name: &str) -> Option<Type> {
    TYPES.iter().copied().find(|t| t.name() == name)
}

fn basic_unit(card: &Card) -> Option<Unit> {
    let name = card.provides.as_deref()?;
    TYPES.iter().find(|t| t.name() == name).map(|t| Unit(vec![*t]))
}

const TYPES: [Type; 10] = [
    Type::Grass,
    Type::Fire,
    Type::Water,
    Type::Lightning,
    Type::Psychic,
    Type::Fighting,
    Type::Darkness,
    Type::Metal,
    Type::Dragon,
    Type::Colorless,
];

/// Whether the units pay the cost (symbols as `cards.json` names them): a matching of units
/// to symbols, each typed symbol by a unit of its type, then {C} by any units left.
pub fn pays_cost(units: &[Unit], cost: &[String]) -> bool {
    let typed: Vec<&str> = cost
        .iter()
        .map(String::as_str)
        .filter(|s| *s != Type::Colorless.name())
        .collect();
    if units.len() < cost.len() {
        return false;
    }
    // Kuhn's augmenting paths: `owner[u]` is the typed symbol unit `u` pays.
    fn augment(
        i: usize,
        typed: &[&str],
        units: &[Unit],
        seen: &mut [bool],
        owner: &mut [Option<usize>],
    ) -> bool {
        for u in 0..units.len() {
            if seen[u] || !units[u].counts_for(typed[i]) {
                continue;
            }
            seen[u] = true;
            if owner[u].is_none_or(|j| augment(j, typed, units, seen, owner)) {
                owner[u] = Some(i);
                return true;
            }
        }
        false
    }
    let mut owner = vec![None; units.len()];
    (0..typed.len()).all(|i| augment(i, &typed, units, &mut vec![false; units.len()], &mut owner))
}

/// A Pokémon's Ability and attacks (by name, in printed order) that have no effect an offered
/// analysis reads (`support`): they aren't offered (`docs/engine.md`, "Unsupported cards").
/// None for other kinds of card, which are supported or blank as a whole.
pub fn unsupported_parts(card: &Card) -> Vec<&str> {
    let mut names = Vec::new();
    for name in support::missing(card, &support::OFFERED)
        .into_iter()
        .filter_map(|p| p.name)
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The card's support and review status against the analyses the site offers
/// (`support::OFFERED`).
pub fn status(card: &Card) -> Status {
    status_against(card, &support::OFFERED)
}

/// The card's support and review status against these analyses (ADR 0006): supported when
/// every part an offered goal kind could read, under an offered horizon, has its effect (a
/// Pokémon's Ability and each of its attacks, a Trainer's card file, what an Energy provides,
/// each continuous effect its card file declares). Its review is its card file's, if it has
/// one; what's worked out from `cards.json` alone (vanilla, Basic Energy, an approved
/// template) is verified.
pub fn status_against(card: &Card, offered: &support::Offered) -> Status {
    if !support::missing(card, offered).is_empty() {
        return Status::Unsupported;
    }
    Status::Supported(of(&card.id).map_or(Review::Verified, |def| def.review))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_file_is_keyed_by_a_display_print_with_its_name_and_kind() {
        let cards = testing::cards();
        let mut seen = std::collections::HashSet::new();
        for def in ALL.iter().map(|def| def()) {
            assert!(seen.insert(def.print), "two card files for {}", def.print);
            let card = cards
                .of_print(def.print)
                .unwrap_or_else(|| panic!("{} isn't in cards.json", def.print));
            // The card file's kind is the card's: `item:` on an Item, `supporter:` on a
            // Supporter, attacks and an Ability on a Pokémon, and an Ability only on a card
            // that has one.
            let kind_matches = match &def.effect {
                CardEffect::Item(_) => card.trainer.as_deref() == Some("Item"),
                CardEffect::Supporter(_) => card.trainer.as_deref() == Some("Supporter"),
                CardEffect::Pokemon(pokemon) => {
                    card.kind == Kind::Pokemon && (pokemon.ability.is_none() || !card.abilities.is_empty())
                }
                CardEffect::Energy(_) => card.kind == Kind::Energy && !card.basic,
                CardEffect::Tool => card.is_tool(),
                CardEffect::Stadium => card.is_stadium(),
            };
            assert!(kind_matches, "{}'s card file doesn't fit its kind", def.name);
            // Attack rules are an attack's own.
            let others: Vec<&Script> = match &def.effect {
                CardEffect::Item(s) | CardEffect::Supporter(s) => vec![s],
                CardEffect::Pokemon(p) => p.ability.iter().map(|a| &a.script).collect(),
                CardEffect::Energy(e) => e.on_attach.iter().map(|t| &t.script).collect(),
                CardEffect::Tool | CardEffect::Stadium => Vec::new(),
            };
            assert!(
                others.iter().all(|s| s.rules == dsl::AttackRules::default()),
                "{}: attack rules on a script that isn't an attack's",
                def.name
            );
            assert_eq!(
                card.id, def.print,
                "{} isn't {}'s display print",
                def.print, def.name
            );
            assert_eq!(card.name, def.name);
            for m in &def.continuous {
                match m.source {
                    crate::engine::continuous::Source::Ability => assert!(
                        !matches!(def.effect, CardEffect::Pokemon(_)) || !card.abilities.is_empty(),
                        "{} has no Ability for its continuous effects",
                        def.name
                    ),
                    crate::engine::continuous::Source::Attack(attack) => assert!(
                        card.attacks.iter().any(|a| a.name == attack),
                        "{} has no attack {attack}",
                        def.name
                    ),
                    _ => {}
                }
            }
            if let CardEffect::Pokemon(pokemon) = &def.effect {
                for (attack, script) in &pokemon.attacks {
                    let printed = card.attacks.iter().find(|a| a.name == *attack);
                    assert!(printed.is_some(), "{} has no attack {attack}", def.name);
                    // `damage_for_each` exactly when the printed damage isn't a flat number.
                    let flat = matches!(printed.and_then(|a| a.damage), None | Some(Damage::Flat(_)));
                    let worked_out = script
                        .steps
                        .iter()
                        .any(|e| matches!(e, crate::engine::Effect::AttackDamage { .. }));
                    assert_eq!(
                        flat, !worked_out,
                        "{}'s {attack}: damage_for_each is for damage other than a flat number, and only it",
                        def.name
                    );
                }
            }
        }
    }

    #[test]
    fn the_test_only_blank_cards_are_blank_items_and_a_blank_supporter() {
        let cards = testing::cards();
        for (print, trainer) in [
            (testing::BLANK_ITEM, "Item"),
            (testing::BLANK_ITEM_2, "Item"),
            (testing::BLANK_SUPPORTER, "Supporter"),
        ] {
            let card = cards.of_print(print).unwrap_or_else(|| panic!("{print}"));
            assert_eq!(card.trainer.as_deref(), Some(trainer));
            assert_eq!(card.id, print);
            assert_eq!(status(card), Status::Unsupported);
        }
        // Not in the real card data: the site never sees them.
        assert!(testing::real_cards().of_print(testing::BLANK_ITEM).is_none());
    }

    /// The fast guard: tests elsewhere rely on these cards having no card file.
    #[test]
    fn no_card_file_claims_a_card_the_tests_use_as_blank() {
        let cards = testing::real_cards();
        for def in ALL.iter().map(|def| def()) {
            assert!(
                !def.print.starts_with(testing::TEST_ONLY_SET),
                "{}: {} is a test-only print",
                def.name,
                def.print
            );
        }
        for print in testing::USED_AS_BLANK {
            let card = cards.of_print(print).unwrap_or_else(|| panic!("{print}"));
            assert!(
                of(&card.id).is_none(),
                "{} ({print}) now has a card file, but solver tests use it as blank. Swap it for \
                 testing::BLANK_ITEM or BLANK_SUPPORTER there (or check those tests still hold), \
                 then take it off testing::USED_AS_BLANK.",
                card.name
            );
        }
    }

    #[test]
    fn the_test_only_kit_has_card_files_and_no_real_card_file_uses_the_unclassified_effect() {
        let cards = testing::cards();
        for print in [
            testing::HAND_SIZE_SUPPORTER,
            testing::DRAW_4_SUPPORTER,
            testing::DAMAGE_ITEM,
            testing::UNCLASSIFIED_ITEM,
            testing::DRAW_2_POKEMON,
            testing::ENERGY_DRAW_2_POKEMON,
            testing::ENERGY_DRAW_3_SUPPORTER,
        ] {
            let card = cards.of_print(print).unwrap_or_else(|| panic!("{print}"));
            assert_eq!(status(card), Status::Supported(Review::Draft), "{print}");
            assert!(testing::real_cards().of_print(print).is_none(), "{print}");
        }
        for def in ALL.iter().map(|def| def()) {
            assert!(
                !format!("{:?}", def.effect).contains("Unclassified"),
                "{} uses the test-only unclassified effect",
                def.name
            );
        }
    }

    fn status_of(print: &str) -> Status {
        status(testing::cards().of_print(print).unwrap())
    }

    #[test]
    fn a_card_file_wins_over_the_template() {
        // Gligar (PFL-49), Poison Jab: "Your opponent's Active Pokémon is now Poisoned." The
        // template alone would make it verified; its card file is a draft.
        assert_eq!(status_of("PFL-49"), Status::Supported(Review::Draft));
    }

    #[test]
    fn a_card_is_supported_only_when_every_part_has_an_effect() {
        // Dudunsparce (PRE-80): Run Away Draw in its card file, Land Crush 90 vanilla.
        assert_eq!(status_of("PRE-80"), Status::Supported(Review::Draft));
        // Mr. Mime (TEF-63): Eerie Wave in its card file, Look-Alike Show not.
        assert_eq!(status_of("TEF-63"), Status::Unsupported);
        // Meowth ex (POR-62): Last-Ditch Catch in its card file, Tuck Tail not.
        assert_eq!(status_of("POR-62"), Status::Unsupported);
        // Ultra Ball (30C-128) has a card file; Gravity Mountain (SSP-177) doesn't.
        assert_eq!(status_of("30C-128"), Status::Supported(Review::Draft));
        assert_eq!(status_of("SSP-177"), Status::Unsupported);
    }

    fn parts_of(print: &str) -> Vec<&'static str> {
        unsupported_parts(testing::cards().of_print(print).unwrap())
    }

    #[test]
    fn an_unsupported_pokemon_names_its_parts_without_an_effect() {
        // Mr. Mime (TEF-63): Eerie Wave in its card file, the Look-Alike Show attack not.
        assert_eq!(parts_of("TEF-63"), ["Look-Alike Show"]);
        // Abra (TWM-80): the Teleporter Ability, and Beam 10 vanilla.
        assert_eq!(parts_of("TWM-80"), ["Teleporter"]);
        // Fezandipiti ex (ASC-142): the Flip the Script Ability and Cruel Arrow.
        assert_eq!(parts_of("ASC-142"), ["Flip the Script", "Cruel Arrow"]);
        // Supported, or a card that's unsupported as a whole: no parts to name.
        assert!(parts_of("PRE-80").is_empty());
        assert!(parts_of("SSP-177").is_empty());
    }

    #[test]
    fn the_card_support_data_lists_every_card() {
        let cards = testing::real_cards();
        let data = support_data(cards);
        assert_eq!(data.cards.len(), cards.iter().count());
        let of = |id: &str| data.cards.get(id).cloned();
        assert_eq!(of("MEG-72"), Some(CardSupport::Review(Review::Verified)));
        assert_eq!(of("PFL-49"), Some(CardSupport::Review(Review::Draft)));
        assert_eq!(
            of("TEF-63"),
            Some(CardSupport::Unsupported(vec!["Look-Alike Show".into()]))
        );
        assert_eq!(of("SSP-177"), Some(CardSupport::Unsupported(Vec::new())));
    }

    /// The site's card support data (`web/public/data/card-support.json`), written by `cargo
    /// test` from `cards.json` and the card files, one card a line; CI checks it's current.
    #[test]
    fn writes_the_card_support_data() {
        let data = support_data(testing::real_cards());
        let lines: Vec<String> = data
            .cards
            .iter()
            .map(|(id, status)| format!("{}:{}", serde_json::json!(id), serde_json::json!(status)))
            .collect();
        let json = format!(
            "{{\"version\":{},\"cards\":{{\n{}\n}}}}\n",
            data.version,
            lines.join(",\n")
        );
        let parsed: CardSupportData = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, data);
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../web/public/data/card-support.json"
        );
        if std::fs::read_to_string(path).ok().as_deref() != Some(json.as_str()) {
            std::fs::write(path, json).unwrap();
        }
    }

    #[test]
    fn ultra_ball_and_poke_pad_are_drafts() {
        for print in ["30C-128", "30C-126"] {
            assert_eq!(of(print).map(|d| d.review), Some(Review::Draft));
        }
    }

    #[test]
    fn only_trainers_are_played_from_the_hand() {
        use crate::engine::{Command, Reason};
        const MAKUHITA: &str = "MEG-72";
        const FIGHTING: &str = "MEE-14";
        const GRAVITY_MOUNTAIN: &str = "SSP-177";
        let deck = vec![
            (MAKUHITA.into(), 4),
            (FIGHTING.into(), 52),
            (GRAVITY_MOUNTAIN.into(), 4),
        ];
        let hand = [
            MAKUHITA,
            MAKUHITA,
            GRAVITY_MOUNTAIN,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = testing::your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let makuhita = testing::in_hand(&s, MAKUHITA)[0];
        let energy = testing::in_hand(&s, FIGHTING)[0];
        let stadium = testing::in_hand(&s, GRAVITY_MOUNTAIN)[0];
        let offered = |s: &crate::engine::Session, card| {
            s.legal_commands()
                .into_iter()
                .find(|(c, _)| *c == Command::PlayCard { card })
                .map(|(_, verdict)| verdict)
        };
        // Only Trainers are offered, with a card file or not (blank).
        assert_eq!(offered(&s, makuhita), None);
        assert_eq!(offered(&s, energy), None);
        assert_eq!(offered(&s, stadium), Some(Ok(())));
        assert_eq!(
            s.submit(Command::PlayCard { card: energy }),
            Err(Reason::NotATrainer)
        );
        assert_eq!(
            s.submit(Command::PlayCard { card: makuhita }),
            Err(Reason::NotATrainer)
        );
    }
}
