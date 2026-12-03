# 31: The ceiling with the weights

**Blocked by:** 30 Exact draws after seen cards go back into the deck

**What to build:** `docs/solver.md`, "Ceiling stop": the ceiling weighs each prize split by
ticket 30's weights instead of evenly, and the rule "no ceiling before the first search once
a card of the player's went into the deck, or while one they may still use this turn can put
cards into it" goes. The ceiling stays exact because nothing moves a Prize card; a card that
does (Redeemable Ticket, unsupported) would turn it off while it can be played, when its card
file is written.

**Seams:**
- solver: ceilings by hand after a shuffle-back and draws (the same small boards as
  ticket 28's, weighted).
- solver: the same odds with the ceiling stop on and off at the real nodes this changes:
  before the player's first search, with Lillie's Determination or Dudunsparce in hand or
  played, in the Lucario and Alakazam imports, capped so each finishes. A plain `cargo
  test`, about 30 s at most; it replaces the wide real-node run for this ticket (owner,
  2026-12-02).

**Acceptance criteria:**

- [ ] Weighted ceilings by hand pass.
- [ ] The guard is gone, and the Makuhita ceiling test (the stop keeps the odds after
      Lillie's shuffles seen cards back) passes with the ceiling on there.
- [ ] The real-node comparison test passes in about 30 s or less, not ignored.
