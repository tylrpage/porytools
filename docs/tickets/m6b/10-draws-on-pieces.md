# 10: Draws on pieces: draw groups and thin keyed by the ways left

**Blocked by:** 09

**What to build:** M6a's draw rules (rules 3–5, 7, thin, M6a 09's unknown prizes) on the
pieces: the draw groups keep apart the cards of the ways not dropped (Switch, the Energy of a
short type up to the units needed, the chain's cards, outs that find them), and the harmless
test reads the same. The exactness argument: "Why spent is exact", extended to ways (pruning
is a fact no later play undoes).

**Seams:**
- solver: a shuffle-and-draw Supporter on the Lucario boards (Switch needed): equal to the
  reference search on small decks; a second Fighting Energy beyond the one needed is harmless.
- solver: Lunar Cycle before a draw where the Energy it discards is also the short unit: both
  tracked, equal to the reference.
- solver: `SolveError::NotExact` never fires on the kept boards; never above any of them.

**Acceptance criteria:**

- [ ] Draw groups and thin read the ways left.
- [ ] `docs/solver.md` states the exactness argument for ways.
- [ ] Equal to the reference search on the draw boards above.
