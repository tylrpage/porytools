// Any Energy Attach Item (TEST-28), test-only: "Attach an Energy card from your discard pile to
// 1 of your Benched Pokémon." An attachment by an effect, for the attach trigger's tests
// (Enriching Energy attached this way draws nothing).

card! {
    name: "Any Energy Attach Item",
    print: "TEST-28",
    review: Draft,
    item: attach(Discard, energy(), Bench, pokemon()),
}
