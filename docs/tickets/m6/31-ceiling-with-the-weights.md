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
  - Changed (owner, 2026-12-02): none of those real nodes finishes (all past 200k
    positions), nor do boards from the real decklists with small hands: once seen cards are
    back in the deck, the first search's `Prizes` chance is weighted and has no classes, so
    every board with a real choice is too big to plan. So small decks here (Lillie's with
    Makuhita, Run Away Draw with Dudunsparce), and the real-decklist test moves to ticket 32.

**Acceptance criteria:**

- [x] Weighted ceilings by hand pass.
- [x] The guard is gone, and the Makuhita ceiling test (the stop keeps the odds after
      Lillie's shuffles seen cards back) passes with the ceiling on there.
- [x] (Small decks instead, above.) The on/off comparison passes in a plain `cargo test`,
      not ignored.
