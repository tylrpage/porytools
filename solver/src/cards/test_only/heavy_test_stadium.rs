// Heavy Test Stadium (TEST-23), test-only: "Each Pokémon in play has a Retreat Cost of
// {C}{C}{C}." A set, to test that a set wins over a reduction (`docs/engine.md`, "Cost
// modifiers").

card! {
    name: "Heavy Test Stadium",
    print: "TEST-23",
    review: Draft,
    stadium: retreat_cost(set(&[Colorless, Colorless, Colorless])).to(each_pokemon_in_play()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Reason};

    const AIR_BALLOON: &str = "ASC-181";
    const RIOLU: &str = "SCR-81"; // Retreat Cost 1
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn a_set_wins_over_air_balloons_reduction() {
        let mut s = with_attached_and_hand(
            RIOLU,
            &[MAKUHITA],
            &[FIGHTING, FIGHTING],
            &[HEAVY_STADIUM, AIR_BALLOON],
        );
        let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
        let card = in_hand(&s, AIR_BALLOON)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(_) = s.pause() {
            s.answer(&[Pick::Card(riolu)]).unwrap();
        }
        assert_eq!(crate::engine::continuous::retreat_cost(&s, 0), 0);
        let card = in_hand(&s, HEAVY_STADIUM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // {C}{C}{C}, not {C}: the Balloon's {C}{C} less doesn't apply.
        assert_eq!(crate::engine::continuous::retreat_cost(&s, 0), 3);
        let to = s.state().players[0].bench[0].stack[0];
        assert_eq!(s.submit(Command::Retreat { to }), Err(Reason::RetreatCostNotMet));
        assert_checks(&s);
    }
}
