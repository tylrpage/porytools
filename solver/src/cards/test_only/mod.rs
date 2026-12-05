//! Card files of the test-only cards (set `TEST-`, `testing::TEST_ONLY_CARDS`), a kit made once
//! for the speed-up rules' "looks safe but isn't" tests (ticket M6 35). Only the crate's own
//! tests see them: `cards::of` adds them under `cfg(test)`.

pub mod damage_item;
pub mod draw_2_pokemon;
pub mod draw_4_supporter;
pub mod energy_draw_2_pokemon;
pub mod energy_draw_3_supporter;
pub mod hand_size_supporter;
pub mod search_2_item;
pub mod unclassified_item;

use super::CardDef;

/// Every test-only card file.
pub const ALL: &[fn() -> CardDef] = &[
    damage_item::def,
    draw_2_pokemon::def,
    draw_4_supporter::def,
    energy_draw_2_pokemon::def,
    energy_draw_3_supporter::def,
    hand_size_supporter::def,
    search_2_item::def,
    unclassified_item::def,
];
