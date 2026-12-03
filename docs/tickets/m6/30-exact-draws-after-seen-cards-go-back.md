# 30: Exact draws after seen cards go back into the deck

**Blocked by:** none

**Why:** before the player's first deck search, once cards they saw go back into the deck
(Lillie's Determination), the engine's draws use a lower bound that forgets which copy a
drawn card was, so its odds are wrong both ways and a line can score above the true
ceiling. That is why ticket 28's ceiling is off at node 26 of the Lucario sample, and the
search there prices Lillie's whole 8-card draw.

**What to build:** `docs/engine.md`, "Draws from an unknown deck", **Exact after seen cards
go back in**: the player's prize splits (how many of each print are prized) with weights,
worked out from what the player saw, each draw reweighing them by how likely its prints
were under each split. A draw names prints, never which copy, so no later decision depends
on it. Both of the engine's chances over the unknown deck use the weights:

- the draw from the deck (a `Cards` chance over the cards drawn);
- the search's `Prizes` chance (which prizes the player will find they have when they first
  look at their deck), so a deck search after a Lillie's draw finds a goal card as often as
  it really would. After the search the prizes are known and nothing is weighed.

Position keys include the weights. The board's lists (Known in your deck, Not seen yet)
don't change. Nothing new is stored in the record.

**Seams:**
- engine: a record from the player's view and a draw → each outcome's chance, against a
  brute-force oracle: a small deck with every way the prizes could be dealt, seen cards
  shuffled back, draws, then a deck search, the odds counted over the physical cards.
- engine: the Makuhita example from the spec (one seen Makuhita shuffled back, one never
  seen, 47 unseen, 6 prizes, a Makuhita drawn: the other is prized 6/88).
- solver: the position-keys test (equal keys, equal legal commands) still holds.

**Acceptance criteria:**

- [ ] The brute-force oracle agrees with the engine's draw and `Prizes` chances, with and
      without cards shuffled back, before and after draws.
- [ ] The Makuhita example gives 6/88.
- [ ] The existing Makuhita test (after Lillie's shuffles seen cards back) has its expected
      value from brute force, not 2/7, and passes.
- [ ] With nothing shuffled back, every existing draw test gives the same odds as before.
- [ ] The position-keys test passes.
