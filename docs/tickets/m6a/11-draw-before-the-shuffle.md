# 11: A drawing effect before the Supporter's shuffle

**Blocked by:** none (05 done)

**What to build:** the missed line found in 05 (owner discussion, 2026-12-04): a drawing
Ability used before a shuffle-and-draw Supporter. With Draw 4 Supporter and a Basic Fighting
Energy in hand, the reference search uses Lunar Cycle first (76.5%); the line rules only use
it after the Supporter's draw (73.2%). The general mechanism, not a Lunar Cycle rule:

- **The option.** Before a shuffle-and-draw Supporter, each drawing effect usable now (rule
  5's, by effect) is an option: used now, or kept for after the Supporter's draw. Each is
  valued by its draw groups, the best kept, decided by the numbers (a closed form is a test
  oracle, never the decision).
- **Thin right before the Supporter** (owner): the drawing effect comes first, then in each
  of its groups the rules apply again: the goal holds or the searches reach it, and the line
  stops (no Premium Power Pro played for nothing); otherwise the harmless plays (the cards
  started with and the ones drawn), each search played first or kept (Ultra Ball's burn
  included), then the Supporter. A harmless play only moves a card out of the hand, so its
  order against the draw never changes the odds.
- **Groups before a shuffle count playable cards by their limits.** A group's hands must thin
  the same number of cards, or the Supporter's deck differs and the group's value isn't
  exact. While a shuffle is still to come, the harmless cards split into classes by what
  can be played before it, each count capped at its limit: Energy (up to 1, while the
  turn's attachment is unused), Basics (up to the Bench room), Items, Tools (up to the
  Pokémon without one), a Stadium (up to 1, not the name in play), and the rest together.
  Capping is exact: a card past its limit goes back in the shuffle like any harmless card.
  Outs that no longer help are harmless (a second Lillie's with one in hand, a second
  Meowth ex once a Supporter is in hand): over-splitting is safe but costs positions.
- **The cache at a draw.** The line rules keep a table of draw values by the position's key
  (`key.rs`, as the reference search's table at chance steps: the position, the chance, what
  is left of the action). The Supporter's shuffle puts the hand back, so groups that thinned
  and discarded the same cards reach the same deck and share one valuation. The rules' value
  reads only the position, so a stored value is the one valuing again would give. A branch
  answered from the table is stored not expanded (`next: None`), its line worked out by
  `line_tree_from` when opened. Start with `key.rs`'s keys; key by classes only where the
  draw counts them together.
- **The exactness argument** in `docs/solver.md` extended: hands of a group thin the same
  cards by count and shuffle into decks that differ only in harmless cards, which the
  Supporter's groups count together; the guard of 05 (`SolveError::NotExact`) still checks
  every later draw.

Out of scope, each a rule of its own later: draw until n (it reads the hand's size, so
thinning before it draws more), Iono's shape, a draw behind a coin flip, Dudunsparce, dominance
rules for many drawing effects' orders.

**Seams:**
- solver: the Draw 4 board of 05 with the Basic Fighting Energy in hand (Lunatone and
  Solrock in play, "Riolu in hand" and "2 Riolu"): equal to the reference search (76.5%).
- solver: a closed form by hand for "the only Fighting Energy left is in hand" (1 of 2 Riolu,
  35 cards, Lillie's back to 40: before 47.0%, after 38.0%), and a board where "after" wins
  (many Fighting Energy left in the deck).
- solver: a group whose drawn harmless Item thins before the Supporter, and one drawing 2
  Energy (1 attachment) and one drawing more Basics than the Bench holds, each equal to the
  reference search.
- solver: a line that reaches the goal from the drawing effect's draw plays no harmless card.
- solver: cache on and off give the same answer on every board, and the table holds hits on
  the Energy-in-hand board.
- solver: node 44 with a Basic Fighting Energy in hand (a test-only copy) answers within the
  cap, the table printed.

**Acceptance criteria:**

- [ ] Lunar Cycle before Lillie's is an option, valued against after, the better kept; the
      Draw 4 board equals the reference search.
- [ ] Harmless plays and searches come right before the Supporter, after the drawing
      effect's groups; a group that reaches the goal plays none.
- [ ] Groups before a shuffle count playable cards by their limits; the tests where they
      differ equal the reference search.
- [ ] The cache gives the same answers as without it, and node 44 with the Energy in hand
      answers within the cap.
- [ ] The exactness argument in `docs/solver.md` covers draws before a shuffle.
- [ ] The missed line is marked fixed by this ticket (ticket 08's list, if built first).
