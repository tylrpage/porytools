# 19: Cards that don't matter to the goal as one class

**Blocked by:** 11 Search speed-ups II

**What to build:** the exact search, much faster on big draws, by treating cards that can't
change whether the goal is reached as one class (owner, 2026-12-01, ticket 17). Spec:
`docs/solver.md`, "Search" and "Expectimax" ("cards that act alike as one class, guarded by
a with-and-without test").

- For a goal and the rest of the horizon's turn, a card is **inert** when nothing it can do
  changes the goal's parts except as "some card": discard fodder (Ultra Ball's cost), a
  card in hand, a card shuffled back. Goal cards, cards that draw, search or move cards,
  cards whose play fires a trigger (Meowth ex onto the Bench), and whatever the goal's other
  parts read (In play, Can attack, Energy attached) are never inert. When unsure, not
  inert.
- Inert cards are one class in commands, picks, transposition keys and a chance's outcomes,
  as ticket 11's alike cards are. A line written from the tree names real cards.
- Transposition table at chance steps too, so two draws that differ only in inert cards
  are searched once.
- Optional, if profiling shows it: a cheaper transposition key (ticket 10 measured ~40 µs,
  mostly history facts rescanning the history).

**Seams:**
- solver: the same odds with and without the classes, over the oracle set, the real-node
  set (`solver/tests/solver_speed_ups.rs`) and the Lillie's tiny deck.

**Acceptance criteria:**

- [ ] Every oracle and real-node test gives the same odds with the classes on and off.
- [ ] A test where a card looks inert but isn't (a trigger, a discard that matters) keeps
      it out of the class.
- [ ] Turn 4 of mlucario-ceruledge (Lillie's 8-card draw) is timed beside ticket 11's.
