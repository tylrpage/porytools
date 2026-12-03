# 34: Sure-out groups, then the later draw

**Blocked by:** 33 Thin before the shuffle, more draws dominate, a second Ability copy isn't
an out

**What to build:** the player's draws valued from counts instead of hand by hand, so a big
draw such as Lillie's Determination's 8 cards costs a few groups, not thousands of hands.
Spec: `docs/solver.md`, "Sure-out groups and the rules before a draw", steps 4 and 5, with
the exactness arguments and the owner's worked examples (owner grill, 2026-12-03). In short:

1. **Sure-out groups.** A **sure out** is a drawn card that by itself gets one of the goal's
   cards into the hand for sure: the goal card, or a search that can find one while a copy
   is still in the deck. At node 44 Poké Pad, Fighting Gong and Ultra Ball each find Riolu or
   Solrock, so they are interchangeable. A draw's groups are built from count vectors, never
   by listing hands: whether each goal card is drawn and how many searches are drawn,
   against what is still missing (after Lillie's both cards are missing, since the hand was
   shuffled in). Each group's chance is the multivariate hypergeometric. A covered group is
   worth 1.
   - **Ultra Ball's cost by count:** a sure out only when n − (goal cards kept) − (searches
     played) ≥ 2u for the group (n cards drawn, u Ultra Balls used). One check per group.
     Fails only near an empty deck (owner's example: Lillie's draws the last 3 cards, a goal
     card, Ultra Ball and one card to discard).
   - **Searches that aren't interchangeable:** counts per goal card, matching searches to
     the missing cards.
   - **Exact by a written argument** extending the `Prizes` groups': one example hand per
     group, its line using only goal cards and sure outs within the group's counts, deck
     picks within the copies left, and discards by count. A group whose line breaks the
     argument falls back to its hands: line reuse, else a search each.
2. **A later draw grouped the same way.** A group that isn't covered may still be helped by
   another draw: at node 44, Lunar Cycle draws 3 (Lunatone on the Bench, Solrock in play, a
   Basic Fighting Energy discarded). These groups are keyed by exact counts of each sure-out
   kind drawn and by what the later draw needs (the Energy in hand), and Lunar Cycle's draw
   is valued by sure-out groups in turn. At node 44, about 4 to 8: Lillie's drew a Riolu, a
   Solrock, one search, or nothing useful, each with or without the Energy (owner and
   Claude, 2026-12-03). Replaces ticket 23's item 1b.

**Seams:**
- Solver: decklist + goal → odds, on and off against the plain search on small boards (a
  Lillie's draw with Pad, Gong and Ultra Ball; Lunar Cycle after it).
- Solver: a hand-computed hypergeometric value for one Lillie's board's odds (expected value
  from the formula by hand, not the code).
- Solver: positions searched at a big chance step (groups searched, not hands).
- "Looks safe but isn't": Ultra Ball near an empty deck is not a sure out; a group whose
  example line uses a card the hands differ by falls back to its hands.
- Review: node 44's draws as the solver counts them, read by the owner.

**Acceptance criteria:**

- [ ] On the Lillie's board, the odds equal the plain search's and the hand-computed value,
      and the draw is valued by its groups (positions about the number of groups, not
      hands).
- [ ] Ultra Ball's count check: a near-empty-deck board where it fails gives the plain
      search's odds.
- [ ] A group whose example line breaks the argument falls back to its hands (a test), with
      the plain search's odds.
- [ ] The Lunar Cycle board: groups keyed by exact counts and the Energy, the plain search's
      odds.
- [ ] Each rule's test fails when the rule is loosened (checked once by hand).
- [ ] The whole crate passes, with the 812 kept comparisons.
- [ ] **[owner + me]** Node 44 (without Team Rocket's Petrel, which has no card file): a
      printed table of Lillie's draw as the solver counts it, for the owner's line and its
      main variations (Ultra Ball played before Lillie's, or kept), and of the Lunar Cycle
      groups under it: each group's goal cards and searches drawn and Energy, its chance from
      the formula, its value, and how it was valued (argument, line reuse, or searched). The
      owner checks each against what they'd expect.
