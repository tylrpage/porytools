//! The importer's per-card knowledge (`docs/live-import.md`, "Card knowledge"), until the M4
//! effect DSL replaces it. Each entry has been checked against a real Live log
//! (`solver/tests/fixtures/live/`). Cards not listed fall back to reading their text, and the
//! finished import lists them ("The import doesn't know these cards yet").

use super::cards::Card;

/// Cards (Trainers, and Pokémon by their Ability) whose logged effects the importer has been
/// tested on.
pub const KNOWN: &[&str] = &[
    // Trainers
    "Air Balloon",
    "Binding Mochi",
    "Boss's Orders",
    "Brave Bangle",
    "Buddy-Buddy Poffin",
    "Bug Catching Set",
    "Carmine",
    "Explorer's Guidance",
    "Festival Grounds",
    "Fighting Gong",
    "Gladion's Final Battle",
    "Gravity Mountain",
    "Judge",
    "Lillie's Determination",
    "N's Castle",
    "Night Stretcher",
    "Poké Pad",
    "Secret Box",
    "Switch",
    "Team Rocket's Petrel",
    "Team Rocket's Watchtower",
    "Ultra Ball",
    "Unfair Stamp",
    "Wally's Compassion",
    // Pokémon, by Ability
    "Dipplin",
    "Fezandipiti ex",
    "Hariyama",
    "Lunatone",
    "Meowth ex",
    "N's Zoroark ex",
    "Pecharunt ex",
    "Thwackey",
];

/// Abilities that let the Pokémon attack a second time. Live logs the second attack as the
/// Ability being used, with the attack in a sub-entry ("- Player's Dipplin used Do the
/// Wave …") and its damage breakdown printed first.
pub const SECOND_ATTACK: &[&str] = &["Festival Lead"];

/// How an effect takes cards from the deck, which Live writes the same way ("drew X").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetch {
    /// From the top: a draw.
    Draw,
    /// A search or a look. `whole_deck`: the player saw their whole deck (adds `lookAtDeck`).
    Search { whole_deck: bool },
}

/// How the effect of `card` (its Trainer text, or the named Ability or attack) takes cards.
pub fn fetch(card: &Card, part: Option<&str>) -> Fetch {
    let text = card.effect_text(part).to_lowercase();
    if text.contains("search your deck") {
        Fetch::Search { whole_deck: true }
    } else if text.contains("look at the top") {
        Fetch::Search { whole_deck: false }
    } else {
        Fetch::Draw
    }
}
