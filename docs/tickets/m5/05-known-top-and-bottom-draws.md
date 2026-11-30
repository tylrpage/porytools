# 05: Known deck top and bottom in the fold and engine

**Blocked by:** none

**What to build:** draws that respect a deck's known top and bottom cards. Cards put on top
(Ciphermaniac's Codebreaking, a look that puts cards back) are drawn first; cards put on the
bottom (Recon Directive's other card, Ruler's Roar's rest) aren't drawn until the pool above
them runs out, then come off in order. Both the fold and the engine's draw do this, and the
engine's draw no longer stops as unsupported on a deck with known top cards, or on a pool
smaller than the draw (M4 review, 2026-11-29). A shuffle ends what's known of the order, as
now. Rules: `docs/engine.md`; the deck's shape: `docs/game-format.md`, State.

**Seams:**
- Fold: record → state (deck top, pool and bottom after each draw).
- Engine: record + command → actions (the draw step's outcomes), or a rejection.
- Record check: every engine record passes `check`.

**Acceptance criteria:**

- [ ] With two known top cards, a draw of 3 takes both, then one from the pool as a chance.
- [ ] With a 1-card pool and 2 known bottom cards, a draw of 2 takes the pool card and the
      upper bottom card, with no chance step for the bottom card.
- [ ] The engine's draw is no longer unsupported in either case.
- [ ] A shuffle after cards were put on the bottom returns them to the pool.
