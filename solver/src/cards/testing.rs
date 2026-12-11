//! Small boards for the card files' tests: a game against the passive opponent, built with
//! called outcomes up to your first turn's commands.

use crate::card_data::Cards;
use crate::engine::{Command, Opponent, Outcome, Pause, Pick, Session};
use crate::game::action::{Action, ActionKind, Change, ChangeKind, Coin, ConditionKind, Loc, Note, Zone};
use crate::game::record::{Contents, Node};
use crate::game::state::Conditions;
use crate::game::{Id, Player, Print};

/// The set code of the test-only cards: no real card has it, so no card file can claim one.
pub const TEST_ONLY_SET: &str = "TEST-";
/// A test-only Item with no card file: playing it only moves it to the discard pile.
pub const BLANK_ITEM: &str = "TEST-1";
/// A test-only Supporter with no card file: played as blank, it still counts as the turn's
/// Supporter.
pub const BLANK_SUPPORTER: &str = "TEST-2";
/// A second test-only blank Item, for a test that needs two different ones.
pub const BLANK_ITEM_2: &str = "TEST-3";

// The test-only cards with card files (`cards/test_only/`), a kit for the speed-up rules'
// tests (M6 35).

/// A Supporter that reads the hand's size: "Draw cards until you have 6 cards in your hand."
pub const HAND_SIZE_SUPPORTER: &str = "TEST-4";
/// A Supporter of Lillie's Determination's shape: "Shuffle your hand into your deck. Then,
/// draw 4 cards."
pub const DRAW_4_SUPPORTER: &str = "TEST-5";
/// An Item whose only effect changes damage: "During this turn, your Pokémon's attacks do 30
/// more damage to your opponent's Active Pokémon."
pub const DAMAGE_ITEM: &str = "TEST-6";
/// An Item whose effect (doing nothing) is of a kind no speed-up rule has classified.
pub const UNCLASSIFIED_ITEM: &str = "TEST-7";
/// An Item that searches up to 2 Pokémon into the hand (no real card file does yet).
pub const SEARCH_2_ITEM: &str = "TEST-8";
/// A Basic Pokémon whose Ability is a plain draw: "Once during your turn, you may draw 2
/// cards." (the line rules read a drawing Ability by its effect, not Lunar Cycle's name).
pub const DRAW_2_POKEMON: &str = "TEST-9";
/// A Basic Pokémon whose Ability discards a Basic Fighting Energy from the hand to draw 2, so
/// it competes with Lunar Cycle for the same Energy.
pub const ENERGY_DRAW_2_POKEMON: &str = "TEST-10";
/// A Supporter that discards a Basic Fighting Energy from the hand to draw 3: a Supporter with
/// a discard filter.
pub const ENERGY_DRAW_3_SUPPORTER: &str = "TEST-11";

// Test-only cards for DSL words whose real cards are written separately (owner, 2026-12-04):
// each says its word's text with nothing else.

/// A Stage 1 Fighting Pokémon (from Makuhita) whose Ability draws 2 when it's played from the
/// hand to evolve.
pub const EVOLVE_DRAW_POKEMON: &str = "TEST-12";
/// A Stage 2 Fighting Pokémon (from Evolve Draw Pokémon) whose Ability draws 3 when it's played
/// from the hand to evolve, Rare Candy included.
pub const EVOLVE_DRAW_STAGE_2: &str = "TEST-13";
/// An Item: "Shuffle up to 2 Pokémon from your discard pile into your deck."
pub const RECYCLE_ITEM: &str = "TEST-14";
/// A Supporter: "Draw a card for each of your opponent's Benched Pokémon."
pub const BENCH_DRAW_SUPPORTER: &str = "TEST-15";
/// A Supporter: "Discard up to 2 Pokémon from your hand, and draw 2 cards for each card you
/// discarded in this way."
pub const DISCARD_DRAW_SUPPORTER: &str = "TEST-16";
/// An Item: "Attach a Basic Fighting Energy card from your discard pile to 1 of your Benched
/// Fighting Pokémon."
pub const ENERGY_ATTACH_ITEM: &str = "TEST-17";
/// An Item: "Devolve 1 of your evolved Fighting Pokémon by putting any number of Evolution
/// cards on it into your hand. (That Pokémon can't evolve this turn.)"
pub const DEVOLVE_ITEM: &str = "TEST-18";
/// An Item: "You can use this card only if your opponent has 3 or fewer Prize cards remaining.
/// Your opponent shuffles their hand and puts it on the bottom of their deck. If they put any
/// cards on the bottom of their deck in this way, they draw 3 cards."
pub const HAND_BOTTOM_ITEM: &str = "TEST-19";
/// A test-only Special Energy that provides {C}{C} (`test_only/double_colorless_energy.rs`).
pub const DOUBLE_COLORLESS_ENERGY: &str = "TEST-20";
/// A test-only Special Energy that provides {C}, or {F} while attached to a Basic Pokémon
/// (`test_only/basic_fighting_energy.rs`): a `provides` with a condition.
pub const BASIC_FIGHTING_ENERGY: &str = "TEST-21";
/// A test-only Basic Tera Pokémon with a vanilla {C}{C} attack, Tera Tackle (no card file).
pub const TERA_POKEMON: &str = "TEST-22";
/// A test-only Stadium that sets the Retreat Cost: "Each Pokémon in play has a Retreat Cost of
/// {C}{C}{C}." (`test_only/heavy_test_stadium.rs`).
pub const HEAVY_STADIUM: &str = "TEST-23";
/// A test-only Basic Pokémon whose attack Discount Tackle {C}{C}{C} "costs {C}{C} less" (its
/// own cost text, a modifier sourced by the attack), and Full Tackle {C}{C}{C} with none
/// (`test_only/discount_test_pokemon.rs`).
pub const DISCOUNT_POKEMON: &str = "TEST-24";
/// A test-only Basic Pokémon whose Ability requires it to Knock Out itself: "Once during your
/// turn, you may draw 2 cards. Then, this Pokémon is Knocked Out." (what Damp takes away;
/// `test_only/knock_out_draw_pokemon.rs`).
pub const KNOCK_OUT_DRAW_POKEMON: &str = "TEST-25";
/// A test-only Basic Pokémon whose Ability removes Abilities with no exception: "As long as
/// this Pokémon is in the Active Spot, your opponent's Active Pokémon has no Abilities."
/// (`test_only/remover_test_pokemon.rs`). Two facing each other are a cycle.
pub const REMOVER_POKEMON: &str = "TEST-26";
/// A test-only Basic Pokémon whose free attacks lock out the opponent for their next turn:
/// Clinging Bite (the Defending Pokémon can't retreat), Glare (it can't attack) and Item Jam
/// (they can't play Item cards) (`test_only/clinging_test_pokemon.rs`).
pub const CLINGING_POKEMON: &str = "TEST-27";
/// An Item: "Attach an Energy card from your discard pile to 1 of your Benched Pokémon."
/// (`test_only/any_energy_attach_item.rs`): an attachment by an effect, which never fires an
/// attach trigger.
pub const ANY_ENERGY_ATTACH_ITEM: &str = "TEST-28";

/// A Supporter: "Choose 1: • Draw a card. • Switch your Active Pokémon with 1 of your Benched
/// Pokémon." (`test_only/draw_or_switch_supporter.rs`): the switch is the second mode.
pub const DRAW_OR_SWITCH_SUPPORTER: &str = "TEST-29";

/// An ACE SPEC Item: "Switch your Active Pokémon with 1 of your Benched Pokémon."
/// (`test_only/ace_spec_switch_item.rs`): a switching card Genesect's ACE Nullifier blocks.
pub const ACE_SPEC_SWITCH_ITEM: &str = "TEST-30";

/// A test-only Stadium read by no way this turn: "Each Pokémon in play takes 10 less damage
/// from attacks (after applying Weakness and Resistance)." (`test_only/soft_test_stadium.rs`).
pub const SOFT_STADIUM: &str = "TEST-36";
/// A test-only Stadium that lowers the Retreat Cost: "Each Pokémon in play has a Retreat Cost of
/// {C} less." (`test_only/light_test_stadium.rs`).
pub const LIGHT_STADIUM: &str = "TEST-37";
/// A test-only Tool that raises the Retreat Cost: "The Retreat Cost of the Pokémon this card is
/// attached to is {C} more." (`test_only/heavy_test_tool.rs`).
pub const HEAVY_TOOL: &str = "TEST-38";
/// "Prevent all damage done to the Pokémon this card is attached to by attacks": damage step
/// 6, self-damage too.
pub const GUARD_TOOL: &str = "TEST-39";
/// "Prevent all damage done to the Pokémon this card is attached to by attacks from your
/// opponent's Pokémon": damage step 6, not self-damage.
pub const SHIELD_TOOL: &str = "TEST-40";
/// "Each Pokémon in play has no Weakness and no Resistance": damage steps 3 and 4.
pub const PLAIN_STADIUM: &str = "TEST-41";
/// A test-only Basic Pokémon whose "100-" attack Wane counts heads against its printed damage:
/// "Flip 3 coins. This attack does 50 less damage for each heads."
/// (`test_only/waning_test_pokemon.rs`): damage less for each, not below 0.
pub const WANING_POKEMON: &str = "TEST-42";
/// A test-only Basic Fighting Pokémon whose attack Pierce {F}, 10, says "This attack's damage
/// isn't affected by any effects on your opponent's Active Pokémon."
/// (`test_only/piercing_test_pokemon.rs`): effects on the Defending Pokémon ignored (steps 5
/// and 6), Weakness still applied.
pub const PIERCING_POKEMON: &str = "TEST-43";

/// A test-only Basic Pokémon whose free attack Gather has an "up to" over the discard pile:
/// "Put up to 2 Pokémon from your discard pile into your hand." (`test_only/gathering_test_pokemon.rs`):
/// an attack's "up to" may take 0.
pub const GATHERING_POKEMON: &str = "TEST-31";

/// A test-only Item that searches the deck for an Item: "Search your deck for an Item card,
/// reveal it, and put it into your hand. Then, shuffle your deck." (`test_only/item_search_item.rs`):
/// no real card file searches for an Item yet.
pub const ITEM_SEARCH_ITEM: &str = "TEST-32";

/// A test-only Item that searches the deck for any card: "Search your deck for a card and put
/// it into your hand. Then, shuffle your deck." (`test_only/card_search_item.rs`): a search
/// for "any card", which must take one while the deck has cards.
pub const CARD_SEARCH_ITEM: &str = "TEST-33";
/// A test-only Special Energy whose one unit counts as every type
/// (`test_only/every_type_energy.rs`), as Prism Energy (ASC-216) on a Basic.
pub const EVERY_TYPE_ENERGY: &str = "TEST-34";
/// A Basic Pokémon whose Ability is "Once during your turn, if you have Makuhita in play, you
/// may draw 2 cards.": a drawing out that requires a vanilla Basic in play.
pub const MAKUHITA_DRAW_POKEMON: &str = "TEST-35";

/// A test-only Stage 2 Psychic Pokémon that evolves from Kadabra, with no Ability and no
/// attacks: a blank Stage 2 for Rare Candy, devolving and the In play goals (Alakazam MEG-56
/// was one until it got its card file).
pub const BLANK_STAGE_2: &str = "TEST-44";

/// A test-only Basic Pokémon whose Ability places damage counters: "Once during your turn, you
/// may put 3 damage counters on your opponent's Active Pokémon." (`test_only/hexing_test_pokemon.rs`):
/// a Knock Out from an Ability's counters, mid-turn.
pub const HEXING_POKEMON: &str = "TEST-45";

/// A test-only Item: "Flip a coin. If heads, during this turn, your Pokémon's attacks do 30
/// more damage to your opponent's Active Pokémon (before applying Weakness and Resistance)."
/// (`test_only/lucky_damage_item.rs`): a "During this turn" effect under a coin flip.
pub const LUCKY_DAMAGE_ITEM: &str = "TEST-46";

/// A test-only Item: "If you have Riolu in play, during this turn, your Pokémon's attacks do 30
/// more damage to your opponent's Active Pokémon (before applying Weakness and Resistance)."
/// (`test_only/riolu_damage_item.rs`): a "During this turn" effect under a condition.
pub const RIOLU_DAMAGE_ITEM: &str = "TEST-47";

/// A test-only Basic Pokémon whose Ability Shelter is "Prevent all damage done to your Pokémon
/// by attacks from your opponent's Pokémon." (`test_only/sheltering_test_pokemon.rs`): a
/// prevention on the Active from the Bench.
pub const SHELTERING_POKEMON: &str = "TEST-48";

/// A test-only Basic Pokémon whose Ability Sturdy is "This Pokémon takes 30 less damage from
/// attacks (after applying Weakness and Resistance)." (`test_only/sturdy_test_pokemon.rs`):
/// damage step 5 held by the Pokémon itself.
pub const STURDY_POKEMON: &str = "TEST-49";

/// A test-only Tool with rules text and no card file, so it stays Unsupported: the example
/// for the unsupported-card tests (a real card there gets supported later and breaks them).
pub const UNSUPPORTED_TOOL: &str = "TEST-50";

/// A test-only Item: "Put an Item card from your discard pile into your hand."
/// (`test_only/item_recovery_item.rs`). No real card file takes an Item back from the discard
/// pile; this one lets the map of ways' tests take Switch back (ticket M6c 06).
pub const ITEM_RECOVERY_ITEM: &str = "TEST-51";

/// Real cards the solver tests use as blank (an Ability or attack text with no card file).
/// The fast guard (`no_card_file_claims_a_card_the_tests_use_as_blank`) fails, naming the
/// card, once one gets a card file.
pub const USED_AS_BLANK: &[&str] = &[
    "ASC-159", // Drakloak
    "ASC-160", // Dragapult ex
    "MEG-127", // Risky Ruins
];

const TEST_ONLY_CARDS: &str = r#"[
    {"kind": "trainer", "name": "Blank Item", "trainer": "Item", "id": "TEST-1",
     "rules": ["A test-only Item with no card file."]},
    {"kind": "trainer", "name": "Blank Supporter", "trainer": "Supporter", "id": "TEST-2",
     "rules": ["A test-only Supporter with no card file."]},
    {"kind": "trainer", "name": "Second Blank Item", "trainer": "Item", "id": "TEST-3",
     "rules": ["Another test-only Item with no card file."]},
    {"kind": "trainer", "name": "Hand Size Supporter", "trainer": "Supporter", "id": "TEST-4",
     "rules": ["Draw cards until you have 6 cards in your hand."]},
    {"kind": "trainer", "name": "Draw 4 Supporter", "trainer": "Supporter", "id": "TEST-5",
     "rules": ["Shuffle your hand into your deck. Then, draw 4 cards."]},
    {"kind": "trainer", "name": "Damage Item", "trainer": "Item", "id": "TEST-6",
     "rules": ["During this turn, your Pokémon's attacks do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance)."]},
    {"kind": "trainer", "name": "Unclassified Item", "trainer": "Item", "id": "TEST-7",
     "rules": ["A test-only Item whose effect no speed-up rule has classified."]},
    {"kind": "trainer", "name": "Search 2 Item", "trainer": "Item", "id": "TEST-8",
     "rules": ["Search your deck for up to 2 Pokémon, reveal them, and put them into your hand. Then, shuffle your deck."]},
    {"kind": "pokemon", "name": "Draw 2 Pokémon", "stage": "Basic", "hp": 70, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Draw 2", "text": "Once during your turn, you may draw 2 cards."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-9"},
    {"kind": "pokemon", "name": "Energy Draw 2 Pokémon", "stage": "Basic", "hp": 70, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Energy Draw 2", "text": "Once during your turn, you may discard a Basic Fighting Energy card from your hand in order to use this Ability. Draw 2 cards."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-10"},
    {"kind": "trainer", "name": "Energy Draw 3 Supporter", "trainer": "Supporter", "id": "TEST-11",
     "rules": ["You can use this card only if you discard a Basic Fighting Energy card from your hand. Draw 3 cards."]},
    {"kind": "pokemon", "name": "Evolve Draw Pokémon", "stage": "Stage 1", "evolvesFrom": "Makuhita", "hp": 100,
     "types": ["Fighting"], "tags": [],
     "abilities": [{"name": "Evolve Draw", "text": "Once during your turn, when you play this Pokémon from your hand to evolve 1 of your Pokémon, you may use this Ability. Draw 2 cards."}],
     "attacks": [], "retreat": 2, "rules": [], "id": "TEST-12"},
    {"kind": "pokemon", "name": "Evolve Draw Stage 2", "stage": "Stage 2", "evolvesFrom": "Evolve Draw Pokémon", "hp": 160,
     "types": ["Fighting"], "tags": [],
     "abilities": [{"name": "Evolve Draw 3", "text": "Once during your turn, when you play this Pokémon from your hand to evolve 1 of your Pokémon, you may use this Ability. Draw 3 cards."}],
     "attacks": [], "retreat": 2, "rules": [], "id": "TEST-13"},
    {"kind": "trainer", "name": "Recycle Item", "trainer": "Item", "id": "TEST-14",
     "rules": ["Shuffle up to 2 Pokémon from your discard pile into your deck."]},
    {"kind": "trainer", "name": "Bench Draw Supporter", "trainer": "Supporter", "id": "TEST-15",
     "rules": ["Draw a card for each of your opponent's Benched Pokémon."]},
    {"kind": "trainer", "name": "Discard Draw Supporter", "trainer": "Supporter", "id": "TEST-16",
     "rules": ["Discard up to 2 Pokémon from your hand, and draw 2 cards for each card you discarded in this way."]},
    {"kind": "trainer", "name": "Energy Attach Item", "trainer": "Item", "id": "TEST-17",
     "rules": ["Attach a Basic Fighting Energy card from your discard pile to 1 of your Benched Fighting Pokémon."]},
    {"kind": "trainer", "name": "Devolve Item", "trainer": "Item", "id": "TEST-18",
     "rules": ["Devolve 1 of your evolved Fighting Pokémon by putting any number of Evolution cards on it into your hand. (That Pokémon can't evolve this turn.)"]},
    {"kind": "trainer", "name": "Hand Bottom Item", "trainer": "Item", "id": "TEST-19",
     "rules": ["You can use this card only if your opponent has 3 or fewer Prize cards remaining.", "Your opponent shuffles their hand and puts it on the bottom of their deck. If they put any cards on the bottom of their deck in this way, they draw 3 cards."]},
    {"kind": "energy", "name": "Double Colorless Test Energy", "basic": false, "id": "TEST-20",
     "rules": ["As long as this card is attached to a Pokémon, it provides {C}{C} Energy."]},
    {"kind": "energy", "name": "Basic Fighting Test Energy", "basic": false, "id": "TEST-21",
     "rules": ["As long as this card is attached to a Pokémon, it provides {C} Energy. If this card is attached to a Basic Pokémon, it provides {F} Energy instead."]},
    {"kind": "pokemon", "name": "Tera Test Pokémon", "stage": "Basic", "hp": 100, "types": ["Colorless"], "tags": ["Tera"],
     "abilities": [], "attacks": [{"name": "Tera Tackle", "cost": ["Colorless", "Colorless"], "damage": "30", "text": ""}],
     "retreat": 1, "rules": [], "id": "TEST-22"},
    {"kind": "trainer", "name": "Heavy Test Stadium", "trainer": "Stadium", "id": "TEST-23",
     "rules": ["Each Pokémon in play has a Retreat Cost of {C}{C}{C}."]},
    {"kind": "pokemon", "name": "Discount Test Pokémon", "stage": "Basic", "hp": 100, "types": ["Colorless"], "tags": [],
     "abilities": [], "attacks": [
       {"name": "Discount Tackle", "cost": ["Colorless", "Colorless", "Colorless"], "damage": "30", "text": "This attack costs {C}{C} less."},
       {"name": "Full Tackle", "cost": ["Colorless", "Colorless", "Colorless"], "damage": "30", "text": ""}],
     "retreat": 1, "rules": [], "id": "TEST-24"},
    {"kind": "pokemon", "name": "Knock Out Draw Test Pokémon", "stage": "Basic", "hp": 60, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Final Draw", "text": "Once during your turn, you may draw 2 cards. Then, this Pokémon is Knocked Out."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-25"},
    {"kind": "pokemon", "name": "Remover Test Pokémon", "stage": "Basic", "hp": 90, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Hush", "text": "As long as this Pokémon is in the Active Spot, your opponent's Active Pokémon has no Abilities."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-26"},
    {"kind": "pokemon", "name": "Clinging Test Pokémon", "stage": "Basic", "hp": 90, "types": ["Colorless"], "tags": [],
     "abilities": [], "attacks": [
        {"name": "Clinging Bite", "cost": [], "damage": "", "text": "During your opponent's next turn, the Defending Pokémon can't retreat."},
        {"name": "Glare", "cost": [], "damage": "", "text": "During your opponent's next turn, the Defending Pokémon can't attack."},
        {"name": "Item Jam", "cost": [], "damage": "", "text": "During your opponent's next turn, they can't play any Item cards from their hand."}],
     "retreat": 1, "rules": [], "id": "TEST-27"},
    {"kind": "trainer", "name": "Any Energy Attach Item", "trainer": "Item", "id": "TEST-28",
     "rules": ["Attach an Energy card from your discard pile to 1 of your Benched Pokémon."]},
    {"kind": "trainer", "name": "Draw or Switch Supporter", "trainer": "Supporter", "id": "TEST-29",
     "rules": ["Choose 1: • Draw a card. • Switch your Active Pokémon with 1 of your Benched Pokémon."]},
    {"kind": "trainer", "name": "ACE SPEC Switch Test Item", "trainer": "Item", "aceSpec": true, "id": "TEST-30",
     "rules": ["Switch your Active Pokémon with 1 of your Benched Pokémon."]},
    {"kind": "pokemon", "name": "Gathering Test Pokémon", "stage": "Basic", "hp": 90, "types": ["Colorless"], "tags": [],
     "abilities": [], "attacks": [
        {"name": "Gather", "cost": [], "damage": "", "text": "Put up to 2 Pokémon from your discard pile into your hand."}],
     "retreat": 1, "rules": [], "id": "TEST-31"},
    {"kind": "trainer", "name": "Item Search Item", "trainer": "Item", "id": "TEST-32",
     "rules": ["Search your deck for an Item card, reveal it, and put it into your hand. Then, shuffle your deck."]},
    {"kind": "trainer", "name": "Card Search Item", "trainer": "Item", "id": "TEST-33",
     "rules": ["Search your deck for a card and put it into your hand. Then, shuffle your deck."]},
    {"kind": "energy", "name": "Every Type Test Energy", "basic": false, "id": "TEST-34",
     "rules": ["As long as this card is attached to a Pokémon, it provides every type of Energy but provides only 1 Energy at a time."]},
    {"kind": "pokemon", "name": "Makuhita Draw Pokémon", "stage": "Basic", "hp": 70, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Makuhita Draw", "text": "Once during your turn, if you have Makuhita in play, you may draw 2 cards."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-35"},
    {"kind": "trainer", "name": "Soft Test Stadium", "trainer": "Stadium", "id": "TEST-36",
     "rules": ["Each Pokémon in play takes 10 less damage from attacks (after applying Weakness and Resistance)."]},
    {"kind": "trainer", "name": "Light Test Stadium", "trainer": "Stadium", "id": "TEST-37",
     "rules": ["Each Pokémon in play has a Retreat Cost of {C} less."]},
    {"kind": "trainer", "name": "Heavy Test Tool", "trainer": "Pokémon Tool", "id": "TEST-38",
     "rules": ["The Retreat Cost of the Pokémon this card is attached to is {C} more."]},
    {"kind": "trainer", "name": "Guard Test Tool", "trainer": "Pokémon Tool", "id": "TEST-39",
     "rules": ["Prevent all damage done to the Pokémon this card is attached to by attacks."]},
    {"kind": "trainer", "name": "Shield Test Tool", "trainer": "Pokémon Tool", "id": "TEST-40",
     "rules": ["Prevent all damage done to the Pokémon this card is attached to by attacks from your opponent's Pokémon."]},
    {"kind": "trainer", "name": "Plain Test Stadium", "trainer": "Stadium", "id": "TEST-41",
     "rules": ["Each Pokémon in play has no Weakness and no Resistance."]},
    {"kind": "pokemon", "name": "Waning Test Pokémon", "stage": "Basic", "hp": 90, "types": ["Colorless"], "tags": [],
     "abilities": [], "attacks": [
        {"name": "Wane", "cost": [], "damage": "100-", "text": "Flip 3 coins. This attack does 50 less damage for each heads."}],
     "retreat": 1, "rules": [], "id": "TEST-42"},
    {"kind": "pokemon", "name": "Piercing Test Pokémon", "stage": "Basic", "hp": 90, "types": ["Fighting"], "tags": [],
     "abilities": [], "attacks": [
        {"name": "Pierce", "cost": ["Fighting"], "damage": "10", "text": "This attack's damage isn't affected by any effects on your opponent's Active Pokémon."}],
     "retreat": 1, "rules": [], "id": "TEST-43"},
    {"kind": "pokemon", "name": "Blank Stage 2", "stage": "Stage 2", "evolvesFrom": "Kadabra", "hp": 140,
     "types": ["Psychic"], "tags": [], "abilities": [], "attacks": [], "retreat": 1, "rules": [], "id": "TEST-44"},
    {"kind": "pokemon", "name": "Hexing Test Pokémon", "stage": "Basic", "hp": 70, "types": ["Psychic"], "tags": [],
     "abilities": [{"name": "Hex", "text": "Once during your turn, you may put 3 damage counters on your opponent's Active Pokémon."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-45"},
    {"kind": "trainer", "name": "Lucky Damage Item", "trainer": "Item", "id": "TEST-46",
     "rules": ["Flip a coin. If heads, during this turn, your Pokémon's attacks do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance)."]},
    {"kind": "trainer", "name": "Riolu Damage Item", "trainer": "Item", "id": "TEST-47",
     "rules": ["If you have Riolu in play, during this turn, your Pokémon's attacks do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance)."]},
    {"kind": "pokemon", "name": "Sheltering Test Pokémon", "stage": "Basic", "hp": 70, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Shelter", "text": "Prevent all damage done to your Pokémon by attacks from your opponent's Pokémon."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-48"},
    {"kind": "pokemon", "name": "Sturdy Test Pokémon", "stage": "Basic", "hp": 70, "types": ["Colorless"], "tags": [],
     "abilities": [{"name": "Sturdy", "text": "This Pokémon takes 30 less damage from attacks (after applying Weakness and Resistance)."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-49"},
    {"kind": "trainer", "name": "Unsupported Test Tool", "trainer": "Pokémon Tool", "id": "TEST-50",
     "rules": ["If the Pokémon this card is attached to is Knocked Out by damage from an attack from your opponent's Pokémon, draw 3 cards."]},
    {"kind": "trainer", "name": "Item Recovery Item", "trainer": "Item", "id": "TEST-51",
     "rules": ["Put an Item card from your discard pile into your hand."]}
]"#;

fn read_cards(with_test_only: bool) -> Cards {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../web/public/data/cards.json");
    let json = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let real = Cards::from_json(&json).unwrap();
    if !with_test_only {
        return real;
    }
    let extra = Cards::from_json(TEST_ONLY_CARDS).unwrap();
    Cards::new(real.iter().chain(extra.iter()).cloned().collect())
}

/// The whole card data plus the test-only cards, read once per test thread (each test runs
/// on its own) and kept for its run. Per thread, since `Cards` caches with a `RefCell` and
/// can't be shared.
pub fn cards() -> &'static Cards {
    thread_local! {
        static CARDS: &'static Cards = Box::leak(Box::new(read_cards(true)));
    }
    CARDS.with(|cards| *cards)
}

/// The real card data only, as the site has it (for the card support data).
pub fn real_cards() -> &'static Cards {
    thread_local! {
        static CARDS: &'static Cards = Box::leak(Box::new(read_cards(false)));
    }
    CARDS.with(|cards| *cards)
}

pub fn prints(list: &[&str]) -> Vec<Print> {
    list.iter().map(|p| p.to_string()).collect()
}

/// A session at your first turn's commands, going first: your deck is `deck` and your opening
/// hand `hand`, with its first card as your Active and the next `bench` on your Bench; your
/// prizes are `prizes`, and you draw `draw`.
pub fn your_turn_1(
    deck: Contents,
    hand: &[&str],
    bench: usize,
    prizes: &[&str],
    draw: &str,
) -> Session<'static> {
    your_first_turn(0, deck, hand, bench, prizes, draw)
}

/// As `your_turn_1`, but the passive opponent goes first: your first turn is global turn 2.
pub fn your_turn_1_going_second(
    deck: Contents,
    hand: &[&str],
    bench: usize,
    prizes: &[&str],
    draw: &str,
) -> Session<'static> {
    your_first_turn(1, deck, hand, bench, prizes, draw)
}

fn your_first_turn(
    first: Player,
    deck: Contents,
    hand: &[&str],
    bench: usize,
    prizes: &[&str],
    draw: &str,
) -> Session<'static> {
    let mut s = Session::new_game(cards(), deck, Opponent::Passive, 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(first)]).unwrap();
    s.call(Outcome::Cards(prints(hand))).unwrap();
    let dealt = s.state().players[0].hand.clone();
    s.submit(Command::PlaceStart {
        active: Some(dealt[0]),
        bench: dealt[1..=bench].to_vec(),
    })
    .unwrap();
    s.call(Outcome::Cards(prints(prizes))).unwrap();
    s.call(Outcome::Cards(prints(&[draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// One player's side for `against`: their deck, opening hand (its first card Active, the
/// next `bench` on the Bench), prizes and the draw for their first turn.
pub struct Side<'a> {
    pub deck: Contents,
    pub hand: &'a [&'a str],
    pub bench: usize,
    pub prizes: &'a [&'a str],
    pub draw: &'a str,
}

/// A session at your first turn's commands against an opponent with a known deck (so they
/// can have Benched Pokémon). `first` goes first; when that's the opponent, they draw and end
/// their turn 1.
pub fn against(first: Player, you: Side, them: Side) -> Session<'static> {
    let mut s = Session::new_game(cards(), you.deck, Opponent::Deck(them.deck), 1);
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(first)]).unwrap();
    s.call(Outcome::Cards(prints(you.hand))).unwrap();
    s.call(Outcome::Cards(prints(them.hand))).unwrap();
    for (player, bench) in [(0, you.bench), (1, them.bench)] {
        let dealt = s.state().players[player].hand.clone();
        s.submit(Command::PlaceStart {
            active: Some(dealt[0]),
            bench: dealt[1..=bench].to_vec(),
        })
        .unwrap();
    }
    s.call(Outcome::Cards(prints(you.prizes))).unwrap();
    s.call(Outcome::Cards(prints(them.prizes))).unwrap();
    if first == 1 {
        s.call(Outcome::Cards(prints(&[them.draw]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
    }
    s.call(Outcome::Cards(prints(&[you.draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// Going first, at your turn 1's commands against an opponent with a known deck: your opening
/// hand is `yours` (its first card Active, the next `your_bench` Benched) and theirs `theirs`
/// (likewise), each filled up to 7 with Makuhita (`MEG-72`), as are the rest of both decks,
/// the prizes and the draws. For a board that faces both players' Pokémon (restrictions).
pub fn facing<'a>(
    yours: &[&'a str],
    your_bench: usize,
    theirs: &[&'a str],
    their_bench: usize,
) -> Session<'static> {
    facing_with(0, yours, your_bench, theirs, their_bench)
}

/// As `facing`, going second: the opponent has taken their turn 1 (drawn and ended it), so you
/// can attack on yours.
pub fn facing_going_second<'a>(
    yours: &[&'a str],
    your_bench: usize,
    theirs: &[&'a str],
    their_bench: usize,
) -> Session<'static> {
    facing_with(1, yours, your_bench, theirs, their_bench)
}

fn facing_with<'a>(
    first: Player,
    yours: &[&'a str],
    your_bench: usize,
    theirs: &[&'a str],
    their_bench: usize,
) -> Session<'static> {
    const FILLER: &str = "MEG-72";
    let hand = |cards: &[&'a str]| -> Vec<&'a str> {
        let mut h = cards.to_vec();
        assert!(h.len() <= 7, "too many cards for the opening hand");
        h.resize(7, FILLER);
        h
    };
    let deck = |hand: &[&str]| {
        let mut deck: Contents = Vec::new();
        for print in hand {
            match deck.iter_mut().find(|(p, _)| p == print) {
                Some((_, n)) => *n += 1,
                None => deck.push(((*print).into(), 1)),
            }
        }
        let used: u32 = deck.iter().map(|(_, n)| n).sum();
        match deck.iter_mut().find(|(p, _)| p == FILLER) {
            Some((_, n)) => *n += 60 - used,
            None => deck.push((FILLER.into(), 60 - used)),
        }
        deck
    };
    let (y, t) = (hand(yours), hand(theirs));
    against(
        first,
        Side {
            deck: deck(&y),
            hand: &y,
            bench: your_bench,
            prizes: &[FILLER; 6],
            draw: FILLER,
        },
        Side {
            deck: deck(&t),
            hand: &t,
            bench: their_bench,
            prizes: &[FILLER; 6],
            draw: FILLER,
        },
    )
}

/// The same board after you take your first Prize card into your hand (a `takePrizes`
/// written by hand, since nothing is Knocked Out yet), back at your commands.
pub fn after_taking_a_prize(s: Session<'static>) -> Session<'static> {
    let prize = s.state().players[0].prizes[0];
    let mut record = s.record().clone();
    record.nodes.push(Node {
        parent: None,
        label: None,
        called: false,
        action: std::sync::Arc::new(Action {
            kind: ActionKind::TakePrizes { player: 0, count: 1 },
            changes: vec![Change {
                kind: ChangeKind::Move {
                    cards: vec![prize],
                    to: Loc {
                        zone: Zone::Hand,
                        player: None,
                    },
                },
                note: Note::default(),
            }],
            note: Note::default(),
        }),
    });
    let last = record.nodes.len() - 1;
    let s = Session::at(cards(), record, Some(last), s.passive(), 1).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// The same board after your opponent takes their first `count` Prize cards into their hand
/// (a `takePrizes` written by hand, since nothing is Knocked Out yet), back at your commands.
pub fn after_the_opponent_takes_prizes(s: Session<'static>, count: u32) -> Session<'static> {
    let taken: Vec<Id> = s.state().players[1].prizes[..count as usize].to_vec();
    let mut record = s.record().clone();
    record.nodes.push(Node {
        parent: None,
        label: None,
        called: false,
        action: std::sync::Arc::new(Action {
            kind: ActionKind::TakePrizes { player: 1, count },
            changes: vec![Change {
                kind: ChangeKind::Move {
                    cards: taken,
                    to: Loc {
                        zone: Zone::Hand,
                        player: None,
                    },
                },
                note: Note::default(),
            }],
            note: Note::default(),
        }),
    });
    let last = record.nodes.len() - 1;
    let s = Session::at(cards(), record, Some(last), s.passive(), 1).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// The session's record with one more node after its last, an action with no changes
/// written by hand (a `useAbility` whose effect did nothing), reopened there.
pub fn with_action(s: &Session, kind: ActionKind) -> Session<'static> {
    let mut record = s.record().clone();
    record.nodes.push(Node {
        parent: None,
        label: None,
        called: false,
        action: std::sync::Arc::new(Action {
            kind,
            changes: Vec::new(),
            note: Note::default(),
        }),
    });
    let last = record.nodes.len() - 1;
    Session::at(cards(), record, Some(last), s.passive(), 1).unwrap()
}

/// The session's record as you saw it (projected to you), with the first `filled` of your
/// prizes filled in as a Live import holds the prizes you named, reopened at its last node.
pub fn as_you_saw_it(s: &Session, filled: usize) -> Session<'static> {
    let record = s.record();
    let mut seen = crate::game::project(record, 0).unwrap();
    let node = record
        .nodes
        .iter()
        .position(|n| n.action.kind == ActionKind::SetPrizes { player: 0 })
        .expect("prizes set");
    let (ChangeKind::FromDeck { cards: dealt, .. }, ChangeKind::FromDeck { cards: shown, .. }) = (
        &record.nodes[node].action.changes[0].kind,
        &mut std::sync::Arc::make_mut(&mut seen.nodes[node].action).changes[0].kind,
    ) else {
        panic!("setPrizes deals with a fromDeck");
    };
    for (prize, card) in shown.iter_mut().zip(dealt).take(filled) {
        prize.card = card.card.clone();
    }
    at_the_end(s, seen)
}

/// As `as_you_saw_it`, but every look at your deck so far lost its contents, as a Live log
/// that doesn't list a search's cards leaves them: you saw your deck, the record doesn't
/// hold it.
pub fn as_a_log_saw_it(s: &Session, filled: usize) -> Session<'static> {
    let mut seen = as_you_saw_it(s, filled).record().clone();
    for node in &mut seen.nodes {
        for change in &mut std::sync::Arc::make_mut(&mut node.action).changes {
            if let ChangeKind::LookAtDeck { contents, .. } = &mut change.kind {
                *contents = None;
            }
        }
    }
    at_the_end(s, seen)
}

/// A 16-card deck for `one_card_left`'s board: its prints by name.
pub mod one_card_left_prints {
    pub const MAKUHITA: &str = "MEG-72";
    pub const BUDEW: &str = "PRE-4"; // Basic, 30 HP
    pub const DREEPY: &str = "TWM-128"; // Basic, 70 HP
    pub const POFFIN: &str = "TEF-144";
    pub const HILDA: &str = "WHT-84";
    pub const HARIYAMA: &str = "MEG-73"; // Stage 1
    pub const PSYCHIC: &str = "MEE-5";
    pub const FIGHTING: &str = "MEE-14";
}

/// Going second, at your turn 1 from your view as a Live log saw it, with 1 card left in your
/// deck: you've searched it once (Buddy-Buddy Poffin, taking 1 of the 2 Budew left), the log
/// named neither that search's cards nor your prizes (Dreepy, Hariyama, Psychic Energy and 3
/// Fighting Energy). So the unseen cards (that Budew, Dreepy, Hariyama, Psychic and 3
/// Fighting) are 7, the deck 1. In hand: Makuhita (Active), Poffin, Hilda and 3 Fighting.
pub fn one_card_left() -> Session<'static> {
    use one_card_left_prints::*;
    let deck = vec![
        (MAKUHITA.into(), 1),
        (BUDEW.into(), 2),
        (DREEPY.into(), 1),
        (POFFIN.into(), 2),
        (HILDA.into(), 1),
        (HARIYAMA.into(), 1),
        (PSYCHIC.into(), 1),
        (FIGHTING.into(), 7),
    ];
    let hand = [MAKUHITA, POFFIN, POFFIN, HILDA, FIGHTING, FIGHTING, FIGHTING];
    let prizes = [DREEPY, HARIYAMA, PSYCHIC, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    s.answer(&[Pick::Print(BUDEW.into())]).unwrap();
    let s = as_a_log_saw_it(&s, 0);
    assert_eq!(s.state().players[0].deck.count, 1);
    s
}

fn at_the_end(s: &Session, seen: crate::game::record::Record) -> Session<'static> {
    let last = seen.nodes.len() - 1;
    let s = Session::at(cards(), seen, Some(last), s.passive(), 1).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

/// Ends your turn; the passive opponent takes theirs; you draw `draw` for your next turn.
pub fn next_turn(s: &mut Session, draw: &str) {
    s.submit(Command::EndTurn).unwrap();
    s.call(Outcome::Cards(prints(&[draw]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
}

/// Your hand's cards of a print, in hand order.
pub fn in_hand(s: &Session, print: &str) -> Vec<Id> {
    let state = s.state();
    state.players[0]
        .hand
        .iter()
        .copied()
        .filter(|&id| state.print_of(id) == Some(print))
        .collect()
}

/// The changes of the last node of the record.
pub fn last_changes(s: &Session) -> Vec<ChangeKind> {
    let node = s.record().nodes.last().expect("a node");
    node.action.changes.iter().map(|c| c.kind.clone()).collect()
}

/// The session's record with `amount` damage on `pokemon` in its last node (a stand-in for
/// an attack that does it), reopened there.
pub fn with_damage(s: &Session, pokemon: Id, amount: u32) -> Session<'static> {
    with_changes(s, vec![ChangeKind::Damage { pokemon, amount }])
}

/// The session's record with `pokemon` given these Special Conditions in its last node (a
/// stand-in for earlier attacks that did it), reopened there.
pub fn with_conditions(s: &Session, pokemon: Id, conditions: &[ConditionKind]) -> Session<'static> {
    let changes = conditions
        .iter()
        .map(|&add| ChangeKind::Condition {
            pokemon,
            add: Some(add),
            remove: None,
        })
        .collect();
    with_changes(s, changes)
}

/// The session's record with these cards of your hand moved to your discard pile, in this
/// order, in its last node (a stand-in for whatever discarded them), reopened there.
pub fn with_in_discard(s: &Session, cards: &[Id]) -> Session<'static> {
    with_changes(
        s,
        vec![ChangeKind::Move {
            cards: cards.to_vec(),
            to: Loc {
                zone: Zone::Discard,
                player: None,
            },
        }],
    )
}

/// The session's record with these cards of `player`'s hand (one of each print given, in
/// order) put onto their Active in its last node (a stand-in for earlier turns), reopened
/// there: an Evolution card onto its stack, any other card attached.
pub fn with_on_active(s: &Session, player: Player, prints: &[&str]) -> Session<'static> {
    let state = s.state();
    let me = &state.players[player as usize];
    let on = me.active.as_ref().expect("an Active").stack[0];
    let mut taken: Vec<Id> = Vec::new();
    let changes = prints
        .iter()
        .map(|print| {
            let card = *me
                .hand
                .iter()
                .find(|&&id| state.print_of(id) == Some(*print) && !taken.contains(&id))
                .unwrap_or_else(|| panic!("{print} in hand"));
            taken.push(card);
            let evolution = s.card(card).is_some_and(|c| c.evolves_from.is_some());
            ChangeKind::Move {
                cards: vec![card],
                to: Loc {
                    zone: if evolution {
                        Zone::Stack { on }
                    } else {
                        Zone::Attached { on }
                    },
                    player: None,
                },
            }
        })
        .collect();
    with_changes(s, changes)
}

/// The session's record with these changes added to its last node, written by hand, reopened there.
pub fn with_changes(s: &Session, changes: Vec<ChangeKind>) -> Session<'static> {
    let mut record = s.record().clone();
    let last = record.nodes.len() - 1;
    for kind in changes {
        std::sync::Arc::make_mut(&mut record.nodes[last].action)
            .changes
            .push(Change {
                kind,
                note: Note::default(),
            });
    }
    Session::at(cards(), record, Some(last), s.passive(), 1).unwrap()
}

/// Going second, at your commands with `active` as your Active, `bench` on your Bench and
/// `energy` attached to your Active, one a turn in that order (this turn's attachment used).
/// The rest of your 60 cards, the prizes and your draws are Makuhita (`MEG-72`), which does
/// nothing.
pub fn with_attached(active: &str, bench: &[&str], energy: &[&str]) -> Session<'static> {
    with_attached_and_hand(active, bench, energy, &[])
}

/// As `with_attached`, with `extra` in your hand too.
pub fn with_attached_and_hand(
    active: &str,
    bench: &[&str],
    energy: &[&str],
    extra: &[&str],
) -> Session<'static> {
    const FILLER: &str = "MEG-72";
    let mut hand: Vec<&str> = std::iter::once(active)
        .chain(bench.iter().copied())
        .chain(energy.iter().copied())
        .chain(extra.iter().copied())
        .collect();
    assert!(hand.len() <= 7, "too many cards for the opening hand");
    hand.resize(7, FILLER);
    let mut deck: Contents = Vec::new();
    for print in &hand {
        match deck.iter_mut().find(|(p, _)| p == print) {
            Some((_, n)) => *n += 1,
            None => deck.push(((*print).into(), 1)),
        }
    }
    let used: u32 = deck.iter().map(|(_, n)| n).sum();
    match deck.iter_mut().find(|(p, _)| p == FILLER) {
        Some((_, n)) => *n += 60 - used,
        None => deck.push((FILLER.into(), 60 - used)),
    }
    let mut s = your_turn_1_going_second(deck, &hand, bench.len(), &[FILLER; 6], FILLER);
    for (turn, print) in energy.iter().enumerate() {
        if turn > 0 {
            next_turn(&mut s, FILLER);
        }
        let card = in_hand(&s, print)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
    }
    s
}

/// Going second, at your commands with `attacker` as your Active and `energy` Energy cards
/// attached to it, one a turn (your turn 1 for one, your turn 2 for two), against the passive
/// opponent. Your deck is 4 `attacker` and 56 `energy`.
pub fn attacker_ready(attacker: &str, energy: &str, count: u32) -> Session<'static> {
    let deck = vec![(attacker.into(), 4), (energy.into(), 56)];
    let hand = [attacker, energy, energy, energy, energy, energy, energy];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[energy; 6], energy);
    for turn in 0..count {
        if turn > 0 {
            next_turn(&mut s, energy);
        }
        let card = in_hand(&s, energy)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
    }
    s
}

/// Your Active attacks with the attack at `position`; the changes of its `attack` action.
pub fn attack(s: &mut Session, position: u8) -> Vec<ChangeKind> {
    let at = s.record().nodes.len();
    s.submit(Command::Attack { attack: position }).unwrap();
    let node = &s.record().nodes[at];
    assert!(matches!(node.action.kind, ActionKind::Attack { .. }), "{node:?}");
    node.action.changes.iter().map(|c| c.kind.clone()).collect()
}

/// The opponent's Active Pokémon, by its bottom card.
pub fn opponents_active(s: &Session) -> Id {
    s.state().players[1].active.as_ref().unwrap().stack[0]
}

/// The Special Conditions of the opponent's Active Pokémon.
pub fn opponents_conditions(s: &Session) -> Conditions {
    s.state().players[1].active.as_ref().unwrap().conditions
}

/// Fails unless the session's record folds with no consistency errors, as recorded and as
/// each player it can be projected to saw it.
pub fn assert_checks(s: &Session) {
    let record = s.record();
    let errors = crate::game::check(record);
    assert!(errors.is_empty(), "{errors:?}");
    let viewers = match record.viewpoint {
        crate::game::Viewer::All => vec![0, 1],
        crate::game::Viewer::Player(p) => vec![p],
    };
    for viewer in viewers {
        let errors = crate::game::check(&crate::game::project(record, viewer).unwrap());
        assert!(errors.is_empty(), "seen by player {viewer}: {errors:?}");
    }
}
