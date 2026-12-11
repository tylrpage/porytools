// Item Recovery Item (TEST-51), test-only: "Put an Item card from your discard pile into your
// hand." Night Stretcher's shape with an Item filter: no real card file takes an Item back from
// the discard pile yet; this one lets the map of ways' tests take Switch back (ticket M6c 06).

card! {
    name: "Item Recovery Item",
    print: "TEST-51",
    review: Draft,
    item: search(Discard, item(), exactly(1), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";
    const SWITCH: &str = "MEG-130";

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 4),
            (SWITCH.into(), 2),
            (ITEM_RECOVERY_ITEM.into(), 2),
            (FIGHTING.into(), 52),
        ]
    }

    const HAND: [&str; 7] = [
        RIOLU,
        ITEM_RECOVERY_ITEM,
        SWITCH,
        FIGHTING,
        FIGHTING,
        RIOLU,
        FIGHTING,
    ];

    #[test]
    fn puts_an_item_from_the_discard_pile_into_the_hand() {
        let s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        // Switch and a Fighting Energy discarded: only Switch is an Item.
        let switch = in_hand(&s, SWITCH)[0];
        let energy = in_hand(&s, FIGHTING)[0];
        let mut s = with_in_discard(&s, &[energy, switch]);
        let card = in_hand(&s, ITEM_RECOVERY_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, SWITCH), vec![switch]);
        assert_eq!(s.state().players[0].discard, vec![energy, card]);
        assert_checks(&s);
    }

    #[test]
    fn with_no_item_in_the_discard_pile_it_cannot_be_played() {
        let s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        let energy = in_hand(&s, FIGHTING)[0];
        let mut s = with_in_discard(&s, &[energy]);
        let card = in_hand(&s, ITEM_RECOVERY_ITEM)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
