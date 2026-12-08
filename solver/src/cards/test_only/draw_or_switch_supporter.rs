// Draw or Switch Supporter (TEST-29), test-only: "Choose 1: • Draw a card. • Switch your
// Active Pokémon with 1 of your Benched Pokémon." Kieran's shape with the switch second, so a
// test sees the Can attack rules pick the switching mode by its effect, not by its place.

card! {
    name: "Draw or Switch Supporter",
    print: "TEST-29",
    review: Draft,
    supporter: choose_one([Script::from(draw(1)), switch_active().into()]),
}
