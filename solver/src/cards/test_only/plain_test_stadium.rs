// Plain Test Stadium (TEST-41), test-only: "Each Pokémon in play has no Weakness and no
// Resistance." Damage steps 3 and 4 from modifiers (ticket M8 02).

card! {
    name: "Plain Test Stadium",
    print: "TEST-41",
    review: Draft,
    stadium: vec![
        weakness(None).to(each_pokemon_in_play()),
        resistance(None).to(each_pokemon_in_play()),
    ],
}
