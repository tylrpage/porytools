//! The importer's per-card knowledge (`docs/live-import.md`, "Card knowledge"), until the M4
//! effect DSL replaces it. Each entry has been checked against a real Live log
//! (`solver/tests/fixtures/live/`). Cards not listed fall back to reading their text, and the
//! finished import lists them ("The import doesn't know these cards yet").

use crate::card_data::Card;

/// Cards (Trainers, and Pokémon by their Ability) whose logged effects the importer has been
/// tested on.
pub const KNOWN: &[&str] = &[
    // Trainers (and Energy, by their text)
    "Adventure Lantern",
    "Air Balloon",
    "Area Zero Underdepths",
    "Battle Cage",
    "Binding Mochi",
    "Boss's Orders",
    "Brave Bangle",
    "Briar",
    "Buddy-Buddy Poffin",
    "Bug Catching Set",
    "Carmine",
    "Colress's Tenacity",
    "Crispin",
    "Crushing Hammer",
    "Custom Vest",
    "Cyrano",
    "Dawn",
    "Energy Retrieval",
    "Energy Switch",
    "Enriching Energy",
    "Explorer's Guidance",
    "Festival Grounds",
    "Fighting Gong",
    "Forest of Vitality",
    "Friends in Paldea",
    "Gladion's Final Battle",
    "Glass Trumpet",
    "Gravity Mountain",
    "Harlequin",
    "Hero's Cape",
    "Hilda",
    "Ignition Energy",
    "Jamming Tower",
    "Judge",
    "Lana's Aid",
    "Levincia",
    "Lillie's Determination",
    "Lillie's Pearl",
    "Lucky Helmet",
    "Max Rod",
    "Maximum Belt",
    "Mega Rayquaza Cap",
    "Mist Energy",
    "Morty's Conviction",
    "N's Castle",
    "Night Stretcher",
    "Nighttime Mine",
    "Poké Pad",
    "Pokégear 3.0",
    "Precious Trolley",
    "Premium Power Pro",
    "Prime Catcher",
    "Rare Candy",
    "Risky Ruins",
    "Sacred Ash",
    "Secret Box",
    "Special Red Card",
    "Strange Timepiece",
    "Switch",
    "Team Rocket's Petrel",
    "Team Rocket's Watchtower",
    "Telepathic Psychic Energy",
    "Tool Scrapper",
    "Ultra Ball",
    "Unfair Stamp",
    "Wally's Compassion",
    "Wondrous Patch",
    "Xerosic's Machinations",
    // Pokémon, by Ability
    "Alakazam",
    "Dipplin",
    "Dudunsparce",
    "Dusclops",
    "Ethan's Ho-Oh ex",
    "Fezandipiti ex",
    "Hariyama",
    "Kadabra",
    "Lunatone",
    "Mega Kangaskhan ex",
    "Mega Rayquaza ex",
    "Meowth ex",
    "Munkidori",
    "N's Zoroark ex",
    "Pecharunt ex",
    "Tatsugiri",
    "Teal Mask Ogerpon ex",
    "Thwackey",
    "Toxtricity",
    "Yanmega ex",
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
