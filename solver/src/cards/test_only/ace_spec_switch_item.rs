// ACE SPEC Switch Test Item (TEST-30), test-only: an ACE SPEC Item, "Switch your Active Pokémon
// with 1 of your Benched Pokémon." A switching card that Genesect's ACE Nullifier blocks, for
// the line rules' Tool Scrapper way (ticket M6b 11).

card! {
    name: "ACE SPEC Switch Test Item",
    print: "TEST-30",
    review: Draft,
    item: switch_active(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::Command;

    const MAKUHITA: &str = "MEG-72";

    #[test]
    fn it_switches_your_active_with_your_benched_pokemon() {
        let mut s = facing(&[MAKUHITA, MAKUHITA, ACE_SPEC_SWITCH_ITEM], 1, &[MAKUHITA], 0);
        let me = &s.state().players[0];
        let (active, benched) = (me.active.as_ref().unwrap().stack[0], me.bench[0].stack[0]);
        let card = in_hand(&s, ACE_SPEC_SWITCH_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let me = &s.state().players[0];
        assert_eq!(me.active.as_ref().unwrap().stack[0], benched);
        assert_eq!(me.bench[0].stack[0], active);
        assert_checks(&s);
    }
}
