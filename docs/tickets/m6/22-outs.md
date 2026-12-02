# 22: Outs, worked out and shown in the result

**Blocked by:** 21 Generic card words, with Fighting Gong and Lunatone

**What to build:** the goal's **outs**, worked out from the decklist's card files, listed on
every result so the player can spot a missing or unsupported one. Spec: `docs/solver.md`,
"Outs and goal-aware chance steps" (the four kinds of out, and the cards an out needs);
`docs/replay-viewer.md`, "A result" (the "Outs: …" line). No change to the search or its
speed yet: this ticket is the analysis ticket 23 builds on.

**Seams:**
- solver: goal + record + node → outs and the cards they need, expected values from card
  text.
- page: a result shows the outs line, an unsupported out marked.

**Acceptance criteria:**

- [x] Node 26 of the Lucario sample, "Riolu in hand": outs Riolu, Ultra Ball, Poké Pad,
      Fighting Gong, Lillie's Determination, Lunatone (owner, 2026-12-02: Lillie's is in, as
      the drawing-Supporter rule says; outs are named by the card); the Basic Fighting Energy
      Lunar Cycle discards and Solrock are kept as needed by an out.
- [x] Night Stretcher is an out only while a goal card is in the discard pile.
- [x] A drawing Supporter is an out until the turn's Supporter is played; Meowth ex while a
      Supporter it can find is an out (owner, 2026-12-02: any search that can find an out is
      one; at node 26 the only Meowth ex is in hand, so it isn't listed).
- [x] A result shows "Outs: …", an unsupported card among them marked.
