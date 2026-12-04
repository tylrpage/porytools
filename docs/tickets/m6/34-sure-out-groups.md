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

## State (2026-12-03, first session): paused for a design change

**Built and committed** (`SpeedUps::sure_out_groups`, `solver/src/solver/sure_outs.rs`, tests in
`solver/src/solver/tests/sure_out_groups.rs`):
- `9bc6787`: the player's draw in the horizon's turn, from a known deck, for a goal in the hand,
  valued by groups built from count vectors: goal parts, interchangeable sure searches (prints
  that find the same parts, one kind), other tracked cards (outs, needed, not harmless) and
  harmless cards by count. Chances by the closed form. A covered group is worth 1 when the sure
  line of its example reads only the group's counts; a group that isn't covered takes its
  example's value when harmless cards can't matter (no size readers, at most one draw still to
  come, and then each search in the hand finds a goal card still short). New small board
  "Lillie's with Pad, Gong and Ultra Ball": the plain search and the hand-computed
  19,855 / 24,310 (the turn's Energy attached first), 64 positions against 343. Line reuse and
  inert cards are measured with sure-out groups off on both sides.
- `4f96126`: Ultra Ball's cost by count, small board "Draw 4 near an empty deck" (13/35, the
  plain search's; loosening the check gives 0.543). A group's example is its hand with the
  fewest sure outs, then the cheapest searches.
- Criteria met: the first (odds and positions on the Lillie's board), the second (Ultra Ball),
  the whole crate with the 812 kept comparisons.

**Owner calls (2026-12-03), to apply when the work resumes in whatever form:**
- **No falling back to hands**, anywhere: it blows up the positions. The code still falls back
  (a covered group whose line breaks the argument, a group that isn't covered where harmless
  cards may matter): to be removed.
- A covered group's line is **built from the count check's matching** (play those sure outs,
  take those goal cards, discard spare cards), checked step by step by the engine, never found
  by searching the example. If the engine refuses a step, that is an **error, reported**
  (naming the card and the step), not a value.
- **Criterion 3 dropped** (no test of a fallback to hands).
- **Recoveries as sure outs, later**: Night Stretcher is a sure out when a goal card it finds is
  in the discard pile (the same in every hand of a draw), counted like a search.
- Draws before the first deck search (prizes unknown) stay on today's path for now.

**Measured:** a board "Lunar Cycle after Lillie's" (Riolu and Makuhita, Lillie's draws 8 of 16,
Lunar Cycle 3 of the rest) took the plain search 655,973,056 positions (78 min) for 0.991160,
and the speed-ups 4,087. Not kept: too slow to rewrite and too close to 1 to be a good test.
Node 44 still doesn't finish within 20M positions (ticket 23).

**Why paused (owner, 2026-12-03):** the expectimax with speed-ups searches everything the player
could do and proves branches away one rule at a time; a real turn has too many combinations for
that. The owner proposes a **goal-directed planner**: work out the outs first; from them, a
limited set of sequences of cards to play (with rules such as thinning before Lillie's); at
each random effect, the chance of each distinct group of outs by the closed form (as few groups
as possible, never every outcome); then play outs from those groups, never every combination,
expanding only where a play is random again (Lunar Cycle after Lillie's). The engine finds the
outs and gives the board after each play; the solver never plays every order of a hand, and
never lists every outcome of a draw. This changes `CLAUDE.md`'s "search the engine's full
commands, no macro moves" and `docs/solver.md`'s "One solver stays".

**To settle in `/grill-with-docs`** (a fresh session), from this session's discussion:
1. What "exact" means: exact over the line shapes the planner generates, plus dominance rules
   that show the lines it skips can't do better; a card it doesn't model (unsupported,
   unclassified) is said in the answer, not ignored.
2. The current solver kept as the oracle: the small boards' kept odds, the 812 real-node
   comparisons and brute force; the planner gives the same number wherever both finish.
3. What carries over: outs, needed and harmless cards (M6 22, 33), the rules before a draw,
   sure-out groups and their closed-form chances (this ticket), the ceiling; the engine stays
   the referee of legality and board state.
4. Interesting lines: sequences generated from the outs, including the choices a player weighs
   (Fighting Gong before Lillie's, Ultra Ball played or kept, what to thin, Meowth ex taking
   Lillie's or Judge).
5. M7's "Your play vs. best play" and the line tree: the planner values a given line too.
Out: an ADR, `docs/solver.md` rewritten, `CLAUDE.md`'s non-negotiables updated, and tickets in
place of this one's remainder and 17, 20, 25, 29 as they change.

## Outcome of the grill (2026-12-03)

Settled in `/grill-with-docs`: the solver moves to line rules and draw groups
([ADR 0004](../../adr/0004-line-rules-not-exhaustive-search.md); `docs/solver.md`, "Line
rules and draw groups"), milestone M6a in `ROADMAP.md`. The rest of this ticket is cancelled;
the sure-out groups, closed-form chances and Ultra Ball's cost by count built here carry into
M6a's draw groups. On the five points above: (1) the number is sound, not complete: a line's
odds exact, missed lines allowed and found by feedback; (2) the expectimax stays as the
tests' reference, above it a failure, below it a missed line listed, never run automatically
past a minute; (3) as listed, with draw groups keyed by what the line rules read; (4) line
rules generic by effect, options valued and compared (Ultra Ball played or kept);
(5) M7 starts the solver from any node.
