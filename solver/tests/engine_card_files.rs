//! Card files in a real game (ticket M6 21): at a node of an imported Live log, the engine
//! offers the commands the card files make legal.

use porytools_solver::engine::{ChoiceKind, Command, Pause, Pick, Session};
use porytools_solver::game;

mod common;
use common::cards;
use common::solver::import_log;

#[test]
fn at_node_26_of_the_lucario_sample_fighting_gong_can_find_riolu() {
    // Your turn 1, going second: Lunatone benched and an Energy attached, before Lillie's
    // Determination. Fighting Gong is in your hand and your deck has cards.
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    // Node 26 as the replay counts them, from 1.
    let node = Some(25);
    let state = game::fold(&record, node).unwrap();
    let gong = state.players[0]
        .hand
        .iter()
        .copied()
        .find(|&id| {
            state
                .print_of(id)
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == "Fighting Gong")
        })
        .expect("Fighting Gong in hand");

    let mut s = Session::at(&cards, record, node, None, 1).unwrap();
    let command = Command::PlayCard { card: gong };
    let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
    assert_eq!(verdict, Some((command.clone(), Ok(()))));

    // Your first deck search: which unseen cards are prized is a chance, then the search.
    s.submit(command).unwrap();
    while let Pause::Chance(_) = s.pause() {
        s.roll().unwrap();
    }
    let Pause::Choice(search) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 1));
    let riolu_prints: Vec<String> = cards
        .named("Riolu")
        .iter()
        .flat_map(|c| c.prints.clone())
        .collect();
    assert!(
        search
            .options
            .iter()
            .any(|p| matches!(p, Pick::Print(print) if riolu_prints.contains(print))),
        "no Riolu among {:?}",
        search.options
    );
}
