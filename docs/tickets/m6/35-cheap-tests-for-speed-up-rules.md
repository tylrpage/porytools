# 35: Cheap tests for speed-up rules

**Blocked by:** none

**What to build:** a solver speed-up rule (a pruning rule, a merge, a group) can be tested in
minutes instead of an hour, so the many rules still to come stay affordable (owner,
2026-12-03). Today most of a rule's time goes to its tests: each runs the plain search as the
reference, which blows up on anything realistic, so every rule needs a hand-tuned board
(ticket 23's notes: a board with playable blank Items ran past 10 minutes), its own test-only
cards and its own on/off code. Paid once instead:

1. **Kept answers for small boards.** A shared set of small boards and goals, built for
   variety (Lillie's Determination and searches before a draw, Ultra Ball's cost, Lunar
   Cycle, playable blank Items, a `Prizes` chance), with the plain search's odds kept in a
   committed list, as the wide real-node run's 812 comparisons already are. Tests check
   against the list in seconds; the plain search runs only when the list is rewritten (after
   an engine or card-file change, and at a milestone's end, with the wide run). The boards
   can be bigger than today's, since the plain search runs rarely.
2. **Every speed-up checked by default.** The "each speed-up alone gives the plain search's
   odds" check and the kept comparisons run every speed-up flag there is, taken from the
   flags themselves, so a new flag is covered the moment it exists and can't be left out of
   a hand-kept list.
3. **One rule-test helper:** a board and goal, a speed-up on and off → the kept odds both
   ways, and fewer positions with it on (or a stated bound). A rule's own test is then a few
   lines.
4. **A kit of test-only cards**, made once for the rules ahead (as `BLANK_ITEM` and the test
   set already are): a card that reads the hand's size, a Supporter that shuffles the hand in
   and draws 4, an Item whose only effect changes damage, an Item with an effect not yet
   classified. If the hand-size reader needs a new engine word, ask the owner before adding
   it.

What stays per rule after this: the rule, its written exactness argument, and one "looks
safe but isn't" test using the kit (about 20 to 40 minutes a rule).

**Seams:**
- Solver: decklist + goal → odds, against the kept list (the list itself checked once against
  the plain search when written).
- The kept list's rewrite: the plain search over every board, written in the same format as
  the wide run's list.
- Engine: each test-only card through its own card-file test (what it does when played).

**Acceptance criteria:**

- [ ] The small boards' kept list exists and is checked in the whole crate's tests in seconds;
      one command rewrites it with the plain search.
- [ ] Every speed-up flag is in the "each alone" check and the kept comparisons without being
      listed by hand (a new flag added in a test is covered automatically).
- [ ] The rule-test helper exists, and one existing speed-up's test (capped groups' Lillie's
      board) is rewritten with it as the example.
- [ ] The test-only cards exist with their card-file tests.
- [ ] The whole crate passes, with the 812 kept comparisons.
