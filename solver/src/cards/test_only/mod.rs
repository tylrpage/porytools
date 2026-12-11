//! Card files of the test-only cards (set `TEST-`, `testing::TEST_ONLY_CARDS`), a kit made
//! for the speed-up rules' "looks safe but isn't" tests (ticket M6 35), and cards that test
//! DSL words on their own (`card-gaps.md`, 2026-12-04). Only the crate's own tests see them: `cards::of` adds them under `cfg(test)`.

pub mod ace_spec_switch_item;
pub mod any_energy_attach_item;
pub mod basic_fighting_energy;
pub mod bench_draw_supporter;
pub mod card_search_item;
pub mod clinging_test_pokemon;
pub mod damage_item;
pub mod devolve_item;
pub mod discard_draw_supporter;
pub mod discount_test_pokemon;
pub mod double_colorless_energy;
pub mod draw_2_pokemon;
pub mod draw_4_supporter;
pub mod draw_or_switch_supporter;
pub mod energy_attach_item;
pub mod energy_draw_2_pokemon;
pub mod energy_draw_3_supporter;
pub mod every_type_energy;
pub mod evolve_draw_pokemon;
pub mod evolve_draw_stage_2;
pub mod gathering_test_pokemon;
pub mod guard_test_tool;
pub mod hand_bottom_item;
pub mod hand_size_supporter;
pub mod heavy_test_stadium;
pub mod heavy_test_tool;
pub mod hexing_test_pokemon;
pub mod item_recovery_item;
pub mod item_search_item;
pub mod knock_out_draw_pokemon;
pub mod light_test_stadium;
pub mod lucky_damage_item;
pub mod makuhita_draw_pokemon;
pub mod piercing_test_pokemon;
pub mod plain_test_stadium;
pub mod recycle_item;
pub mod remover_test_pokemon;
pub mod riolu_damage_item;
pub mod search_2_item;
pub mod sheltering_test_pokemon;
pub mod shield_test_tool;
pub mod soft_test_stadium;
pub mod sturdy_test_pokemon;
pub mod unclassified_item;
pub mod waning_test_pokemon;

use super::CardDef;

/// Every test-only card file.
pub const ALL: &[fn() -> CardDef] = &[
    ace_spec_switch_item::def,
    any_energy_attach_item::def,
    basic_fighting_energy::def,
    bench_draw_supporter::def,
    card_search_item::def,
    clinging_test_pokemon::def,
    damage_item::def,
    devolve_item::def,
    discard_draw_supporter::def,
    discount_test_pokemon::def,
    double_colorless_energy::def,
    draw_2_pokemon::def,
    draw_4_supporter::def,
    draw_or_switch_supporter::def,
    energy_draw_2_pokemon::def,
    energy_attach_item::def,
    energy_draw_3_supporter::def,
    evolve_draw_pokemon::def,
    evolve_draw_stage_2::def,
    every_type_energy::def,
    gathering_test_pokemon::def,
    guard_test_tool::def,
    hand_bottom_item::def,
    heavy_test_stadium::def,
    heavy_test_tool::def,
    hexing_test_pokemon::def,
    hand_size_supporter::def,
    item_recovery_item::def,
    item_search_item::def,
    knock_out_draw_pokemon::def,
    light_test_stadium::def,
    lucky_damage_item::def,
    makuhita_draw_pokemon::def,
    piercing_test_pokemon::def,
    plain_test_stadium::def,
    recycle_item::def,
    remover_test_pokemon::def,
    riolu_damage_item::def,
    search_2_item::def,
    sheltering_test_pokemon::def,
    shield_test_tool::def,
    soft_test_stadium::def,
    sturdy_test_pokemon::def,
    unclassified_item::def,
    waning_test_pokemon::def,
];
