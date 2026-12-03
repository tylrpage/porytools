// Unclassified Item (TEST-7), test-only: an Item whose effect does nothing, standing in for a
// kind of effect the solver's rules haven't classified yet. A rule that lists what is safe
// must leave it out.

card! {
    name: "Unclassified Item",
    print: "TEST-7",
    review: Draft,
    item: unclassified(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause};
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn played_it_only_goes_to_the_discard_pile() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (FIGHTING.into(), 52),
            (UNCLASSIFIED_ITEM.into(), 4),
        ];
        let hand = [
            RIOLU,
            UNCLASSIFIED_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, UNCLASSIFIED_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        let to = |zone| Loc { zone, player: None };
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![card],
                    to: to(Zone::Pending)
                },
                ChangeKind::Move {
                    cards: vec![card],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_checks(&s);
    }
}
