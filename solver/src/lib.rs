//! porytools solver core. Builds natively (for `cargo test` and batch runs) and to WASM
//! for the site, where `wasm.rs`'s functions are what JavaScript calls.

pub mod card_data;
pub mod cards;
pub mod engine;
pub mod game;
pub mod import;
pub mod memory;
pub mod profile;
pub mod solver;
mod wasm;
