// Piercing Test Pokémon (TEST-43), test-only. Pierce {F}, damage 10: "This attack's damage
// isn't affected by any effects on your opponent's Active Pokémon." Steps 5 and 6 leave out
// every effect on the Defending Pokémon itself, prevention included, and keep those from
// elsewhere, Weakness and Resistance ([compendium 2095](https://compendium.pokegym.net/ruling/2095/),
// 2025-01-16: Safeguard doesn't stop Demolish; `docs/engine.md`, "Modifiers"): no real card
// file says it yet. Its tests are the damage order's (`engine/damage.rs`).

card! {
    name: "Piercing Test Pokémon",
    print: "TEST-43",
    review: Draft,
    attack "Pierce": not_affected_by_effects_on_opponents_active(),
}
