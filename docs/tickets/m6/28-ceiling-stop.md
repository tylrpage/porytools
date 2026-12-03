# 28: Ceiling stop

**Blocked by:** none. Before 23 (owner, 2026-12-02): 23's timings are measured with it on.

**Why:** at node 26 of the Lucario sample ("Riolu"), Fighting Gong first is worth 99.9%: it
finds a Riolu whenever one is in the deck, and misses only when all 3 are prized, where no
line can reach the goal. The search still counts every 8-card draw of Lillie's Determination,
since a decision only stops at 100%. The owner's question (grill, 2026-12-02): "Gong gets the
goal out of the deck 100% of the time if it is in the deck", so nothing can beat it.

**What to build:** `docs/solver.md`, "Search", **Ceiling stop**: a new `SpeedUps::ceiling`.
In the horizon's turn, each position's ceiling (the closed-form chance the goal can still be
met at all, given where its cards may be) for every goal part, And and Or jointly, with the
Energy cap from the decklist; a decision stops trying commands once one reaches it (within
1e-12); a ceiling of 0 exits early for every part. Hints try a search that can find a goal
card before a draw.

**Seams:**
- solver: the same odds with the ceiling stop on and off over the oracle set, the real-node
  set and brute force on the tiny decks (as every speed-up); positions searched, fewer.
- solver: ceilings worked out by hand on small boards (hypergeometric over the unseen
  pool), per part, for And and Or sharing cards, and the Energy cap.
- timing: node 26 "Riolu" and node 44 "Solrock, Riolu" through the real-node timing run,
  with and without it.

**Acceptance criteria:**

- [ ] Every oracle, real-node and brute-force test gives the same odds with it on and off.
- [ ] The line tree is unchanged by it on the real-node set (same best commands and odds).
- [ ] Ceilings by hand: In hand, In play (0 past the place's room), Can attack and Energy
      attached (0 when short of more Energy than the cap), And and Or over shared cards;
      0 or 1 once the prizes are known.
- [ ] Before the first deck search, no ceiling while a card is known in the deck or one the
      player may still use this turn can put cards into it (owner, 2026-12-02: the lower-bound
      deck knowledge can beat a true ceiling there; Lillie's case as a test).
- [ ] (Moved to exact deck knowledge, owner 2026-12-02: node 26 has Lillie's in hand before the
      first search, so it gets no ceiling until then.) Node 26 "Riolu": the line tree opens with Fighting Gong, exact (no "About"), and the
      ignored test `at_node_26_riolu_in_hand_has_a_line_through_fighting_gong` runs; positions
      and times go in `ROADMAP.md`.
