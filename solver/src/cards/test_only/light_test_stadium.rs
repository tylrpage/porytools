// Light Test Stadium (TEST-37), test-only: "Each Pokémon in play has a Retreat Cost of {C}
// less." A lower Retreat Cost, which can only help a way (#120).

card! {
    name: "Light Test Stadium",
    print: "TEST-37",
    review: Draft,
    stadium: retreat_cost(less(&[Colorless])).to(each_pokemon_in_play()),
}
