# 05: A drawing Ability after the draw (Lunar Cycle)

**Blocked by:** 04 Shuffle-and-draw Supporter, split into draw groups

**What to build:** rule 5 of "The line rules" (`docs/solver.md`): a drawing Ability (Lunar
Cycle) when cards are still missing and what it needs is in the hand, then its own draw
groups. A later draw keys its groups by exact counts, since the deck it draws from depends on
what the first draw took ("Draw groups", "Capped where the rules can't tell more"). This is
the owner's line at node 44 of the Lucario sample.

The solver prints node 44's table for the owner: the line, the options with their odds, and
per group its chance, its value and how it was valued.

**Seams:**
- solver: node 44, "Solrock and Riolu in hand" (prizes known), answers within the position
  cap, with the table printed.
- solver: a small board with Lillie's then Lunar Cycle equals the reference search, if that
  runs in under a minute; otherwise its groups' chances against brute force.

**Acceptance criteria:**

- [ ] Node 44 answers within the cap; the line matches the owner's (bench Meowth ex, take
      Lillie's; Ultra Ball played or kept; Premium Power Pro and Lunatone benched; Lillie's
      draws 8; Lunar Cycle in the groups still short).
- [ ] The table prints from a test run on request (not by default).
- [ ] The cap is sized to about 10 s a goal on the owner's desktop, measured here.
