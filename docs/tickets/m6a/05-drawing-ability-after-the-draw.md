# 05: A drawing Ability after the draw (Lunar Cycle)

**Blocked by:** 04 Shuffle-and-draw Supporter, split into draw groups

**What to build:** rule 5 of "The line rules" (`docs/solver.md`): a drawing Ability (Lunar
Cycle) when cards are still missing and what it needs is in the hand, then its own draw
groups. A later draw keys its groups by exact counts, since the deck it draws from depends on
what the first draw took ("Draw groups", "Capped where the rules can't tell more"). This is
the owner's line at node 44 of the Lucario sample.

Generic, not Lunar Cycle-shaped (owner, 2026-12-03):
- Rule 5 by effect: any activated Ability whose script draws, usable now (its conditions met,
  its cost paid from spare cards), never by card name.
- Chained draws to any depth (a Supporter, then an Ability, then another): the exactness
  argument for a group's value (`docs/solver.md`, "Why a draw group's value is exact for the
  line") is rewritten for a line that draws again after the group, with no limit on how many
  draws follow (M6 34's argument allowed at most one).
- A Pokémon with a drawing Ability drawn in a group: the line benches it, then uses the
  Ability, when what it needs is there (Lunatone drawn by Lillie's, Solrock in play, a Basic
  Fighting Energy in hand).
- Several drawing Abilities usable at once are options, each valued by its own draw groups,
  the best kept (as rule 7's Supporters).

Out of scope, each a rule of its own later: draw until n (the "kit cards" missed line), Iono's
shape (the hand to the bottom of the deck), a draw behind a coin flip, Dudunsparce's "if you
drew any, shuffle it in", a drawing Ability used before the Supporter's shuffle.

The solver prints node 44's table for the owner: the line, the options with their odds, and
per group its chance, its value and how it was valued.

**Seams:**
- solver: node 44, "Solrock and Riolu in hand" (prizes known), answers within the position
  cap, with the table printed.
- solver: a small board with Lillie's then Lunar Cycle equals the reference search, if that
  runs in under a minute; otherwise its groups' chances against brute force.
- solver: the same shape with a test-only Pokémon whose Ability is a plain "draw 2" (in
  `cards/test_only/`), so the rule isn't keyed to Lunar Cycle.
- solver: a board where Lillie's draws a Lunatone (Solrock in play, the Energy in hand): the
  line benches it and uses Lunar Cycle; odds by hand or the reference.
- solver: a chain of three draws (a Supporter, then two drawing Abilities), groups summing to
  1 at each step and odds against brute force or the reference.
- solver: two drawing Abilities usable at once, both valued, the better kept.

**Acceptance criteria:**

- [ ] Node 44 answers within the cap; the line matches the owner's (bench Meowth ex, take
      Lillie's; Ultra Ball played or kept; Premium Power Pro and Lunatone benched; Lillie's
      draws 8; Lunar Cycle in the groups still short).
- [ ] Rule 5 reads effects only: the test-only "draw 2" Ability works with no change to the
      rules.
- [ ] A drawing Pokémon drawn in a group is benched and its Ability used.
- [ ] A chain of three draws is valued exactly, and the exactness argument in
      `docs/solver.md` covers any number of draws after a group.
- [ ] Two drawing Abilities usable at once are options, valued, the better kept.
- [ ] The table prints from a test run on request (not by default).
- [ ] The cap is sized to about 10 s a goal on the owner's desktop, measured here.
