# 15: Setup goals from node 0

**Blocked by:** 04 New from a decklist · 06 The Analysis tab · 10 Search speed-ups I

**What to build:** setup odds as goals at node 0 of a new game from a decklist, and at an
import's setup nodes. Spec: `docs/solver.md`, "One flow" and "From where, knowing what";
`docs/replay-viewer.md`, "The goal builder".

- At node 0 the horizon is **By your turn 1** or **By your turn 2**, and **Going first** or
  **Going second** per goal, so one setup Study compares both. The opponent is passive.
- The opening hand and the mulligan redraws are chances (01), with multiset outcomes.
- An import's setup nodes use the same form, with who goes first fixed by the record.
- The result says the horizon in words: "By your turn 2, going second".

**Seams:**
- solver: decks with no search or draw cards match the odds page's exact numbers (by turn
  1 and 2, first and second, mulligans included).
- Replay page: the node 0 horizon and going first / second choices; an import's setup node.

**Acceptance criteria:**

- [ ] For several real decklists with their search and draw cards blanked, the node 0 odds
      equal the odds page's.
- [ ] Going first and going second give different answers where the extra draw matters.
- [ ] On an import's setup node, going first / second isn't offered and follows the record.
- [ ] The timing of a real deck's "by your turn 2" goal is written down.
