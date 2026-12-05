# 15: Spent outs stop tracking cards

**Blocked by:** 14 (Requirement cards are outs)

**What to build:** ticket 13's rule, as the unification states it (`docs/solver.md`, "Outs",
Spent and "Why spent is exact"; ADR 0005). The harmless test and the draw groups read the outs
not spent from the position, never from the whole decklist: a discard filter or a name read in
play tracks a card only while it is a requirement of an out not spent. An out stays unspent
while any copy is where it could still be used (deck, hand, play); a Basic to bench with the
Bench full is spent. Covered requirements still change only the lines proposed.

The missed line of 11 (ticket 13): on the Lunar Cycle board with Blank Supporters and 3 Basic
Fighting Energy in the deck, once Lunar Cycle is used a drawn Energy is attached before the
Supporter's shuffle, one card thinned.

Requirements are read from the card files' scripts by DSL word, never by card name.

**Seams:**
- solver: that board, "Riolu in hand" and "2 Riolu": equal to the reference search (76.48%,
  17.20%), the Energy attached before the Supporter.
- solver: the same board with a second Pokémon whose Ability discards a Basic Fighting Energy
  still in the deck (a test-only card if none fits): the Energy stays tracked, equal to the
  reference search.
- solver: a Supporter's filter once the turn's Supporter is spent no longer tracks its cards,
  equal to the reference search.
- solver: node 44 (88.55%), node 44 with the Energy in hand (92.28%), node 26 (99.91%) and node
  67 keep their odds; positions before and after printed.
- solver: the kept small boards and the real nodes' missed-lines checks pass, with any line
  they now find removed from the list.

**Acceptance criteria:**

- [x] A card is tracked only while it is the goal's, an out not spent, or read by legality or
      knowledge, worked out from the position. (For tracking, "out" is a decklist card that is
      one wherever its copies are: a superset fixed for the turn, `docs/solver.md` "Which
      outs".)
- [x] The Energy-in-the-deck board equals the reference search ("Riolu in hand", 76.48%).
      "2 Riolu" stays at 16.14% vs 17.20%: a different missed line (the hand's Energy played as
      a thin before the shuffle), not a tracking one.
- [x] An out still reachable from the deck keeps its requirement cards tracked.
- [x] `docs/solver.md`'s "Why spent is exact" matches what was built.
- [x] Requirements are read from the card files' scripts by DSL word; no card name or print in
      the out code.
