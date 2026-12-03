# 32: Try a search for a goal card before a draw; node 26 exact

**Blocked by:** 31 The ceiling with the weights

**What to build:** `docs/solver.md`, "Ceiling stop", **Hints**: a card that searches the
deck for a goal card still in it is tried before a card that draws, so the command that
reaches the ceiling comes first (only the order, never the answer). At node 26 of the
Lucario sample (record index 25), "Riolu" this turn: Fighting Gong reaches the ceiling (the
chance not all 3 Riolu are prized), so Lillie's Determination is never tried, and the
answer is exact within the page's budget.

**Seams:**
- solver: record, node and goal → odds and the line tree, with the positions searched
  against the page's exact budget.
- solver: the same odds with hints on and off (as every speed-up).

**Acceptance criteria:**

- [ ] Node 26 "Riolu" this turn answers exactly within the page's exact budget.
- [ ] Its line tree opens with Fighting Gong.
- [ ] `at_node_26_riolu_in_hand_has_a_line_through_fighting_gong` is no longer ignored and
      passes.
- [ ] Timings (node 26 "Riolu", node 44 "Solrock, Riolu") are in `ROADMAP.md`.
