# 23: Goal-aware chance steps

**Blocked by:** 22 Outs, worked out and shown in the result. To finish it: a solver that
builds again (ticket 30's in-progress change to `UnknownDeck` touches the same chance code in
`solver/mod.rs`). Node 26's part also needs ticket 31's ceiling.

**What to build:** exact answers on big draws by counting each chance step over the goal's
out classes instead of every set of prints (owner grill, 2026-12-02). Spec: `docs/solver.md`,
"Outs and goal-aware chance steps", "Capped chance groups" and "Thinning grouped by count".
The ticket as first written:

- each class's chance from the closed form (multivariate hypergeometric over the classes);
- counts the goal can't tell apart capped ("at least 1 Riolu": one or three drawn alike);
- a draw after which the goal holds, with nothing left in the effect, one outcome worth 100%;
- every card that can't change the goal or an out one class, Stadiums, Tools and Items with
  card files included once their effects can't touch the goal or its outs, so thinning is
  "how many", not "which". (Not exact, see "Pitfalls": replaced by "Thinning grouped by
  count".)

## State (2026-12-02, first session)

**Done** (commit `23ae2fb`, `SpeedUps::out_classes`, `solver/inert.rs`; hints in `reach.rs`
and `Search::best_picks`):
- live filters: only search and discard filters a card the player may still use this turn
  carries split inert classes (Meowth ex's Supporter filter dies once it's benched);
- harmless Items (only switch an Active or give a Special Condition) and Stadiums are inert
  for a hand goal while nothing in the decklist takes cards back from the discard pile;
- hints: a search tries the answers that take the goal's cards first (a discard keeps them),
  and a card that can search a goal card is tried before a draw (ticket 32 should check this
  and add only what's missing);
- tests: `solver/src/solver/tests/out_classes.rs`, `out_classes` in the each-speed-up-alone
  oracle; the whole crate and the wide real-node run (6 games, 812 comparisons) give the
  plain search's odds. One speed assertion loosened: inert cards' test now asks under two
  thirds of the positions (the hints shrank the search without them too);
- node 44: Lillie's draw 49,791 outcomes by class → 6,329, searched in 1.4M positions; the
  whole node still not finished at 20M positions (10 min, release, one core).

**Not done:** the items below marked ☐. The most important is **capped chance groups**,
which the first session skipped on a wrong argument (see "Pitfalls").

## State (2026-12-03, second session)

**Capped chance groups, slice 1: the `Prizes` chance** (`SpeedUps::capped_groups`,
`solver/src/solver/groups.rs`, with its exactness argument). Owner calls (2026-12-03): Prizes
first, then draws to the hand; a sure line with a later draw or coin, and a discard of
untracked prints, split their group for now, and both get built later (items 1b and 1c below).
- The key: per tracked print, the copies left in the deck, capped (the goal's prints at its
  highest count, outs and the cards they need at 1). A group's chance is its members' sum;
  the step is summed outcome by outcome in order, so a split search gives the same bits.
- Ceiling 0 at the representative: only the ceiling's prize part (`only_prizes`): mid-effect
  the card being played is in no zone the reach check reads, so the full ceiling said 0 at
  every representative (found by the first test).
- Sure 1: the representative's line (best command and picks down to the goal holding) with
  no chance step or opponent's choice, picks from the deck only of tracked prints within the
  group's counts, never empty, from choices whose least is 0.
- Tests (`solver/src/solver/tests/capped_groups.rs`, `solver/tests/solver_capped_groups.rs`):
  a small Fighting Gong board, the closed form and the plain search agree, 913 positions →
  under 12; a board whose sure line needs Lunar Cycle's later draw splits its group (with the
  rule loosened it gives 0.879 against the plain search's 0.754); capped groups alone in the
  each-speed-up oracle; the split test's exact equality. Node 26 with Fighting Gong played:
  117,719 outcomes in 25 groups (Riolu and 7 tracked outs, about 3 positions each), the odds
  equal to the closed form; the line tree still values every outcome (ticket 25).
- Found: outs miss what a Pokémon already in play needs (Lunatone benched: its Basic Fighting
  Energy isn't "needed" unless a Lunatone is left in the deck), so such picks split groups.
  Sound, fewer merges; worth fixing if node 44 needs it.

**Notes for slice 2 (draws to the hand), from the second session:**
- **Classes.** After the first deck search a draw's outcomes are by class (alike and inert
  cards), and `Search::tracked` gives up (no groups) when a tracked print shares its class
  with another print of the pool. At node 44 that may switch groups off entirely: check
  first, and key by class there if needed (with a pick of a print checked against its class's
  count, and an argument for why that's exact).
- **The ceiling.** After the first search the prizes are known and the ceiling after a draw
  is 0 or 1, as in slice 1. Before it (node 26's Lillie's-first draw) it is a fraction, and
  capped counts don't make it the same in every member: a ceiling-0 group there needs its
  own argument (ticket 32's node).
- **Mid-effect positions.** Use `ceiling_of(s, true)` (the prize part) anywhere the card
  being played is out of every zone; the full ceiling's reach check says 0 there.
- **The hand differs.** A line may play or discard only tracked cards or cards in the hand
  before the draw. A hand discard resolves with no choice when the hand holds no more than
  the count (`Effect::Discard`): it then discards the drawn cards too, so check the line's
  discards, not only its picks. Drawn cards get new ids; the argument is up to which copy.
- **Exactly 1.** A line through a chance sums to 0.9999999999999999, not 1, so `== 1.0` and
  "no chance step" both guard today; 1b will need a tolerance and its own argument.
- **Test boards.** The plain search blows up on playable cards in hand (a board with blank
  Items ran past 10 minutes): use Stage 1s with nothing to evolve (Hariyama, Mega Lucario ex)
  as fillers. Opening hands are 7 cards. Closed forms on an imported node come from the
  record as the player knew it (`game::project` then `game::as_they_knew_it`: the Live log
  knows a prize the player didn't). Check each rule's test by loosening the rule and seeing
  it fail. `solve_leaf`'s positions include the line tree (every outcome valued).
- **Runs.** The whole crate is about 2 minutes. It includes the wide real-node run's kept
  comparisons (`solver_speed_ups`, `tests/fixtures/speed-ups-reference.json`: about 812 node
  and goal pairs with the plain search's odds, checked with the speed-ups only), which is the
  check after each part. The full wide run (`cargo test --release --test solver_speed_ups --
  --ignored --nocapture`, about 32 min, 83% of it goals the fast search can't finish within
  20,000 positions) only rewrites that list: after an engine or card-file change, and at the
  ticket's end. Revert `cargo fmt` changes to files the change doesn't touch.

## State (2026-12-03, third session)

**Draws to the hand by line reuse** (item 1a, `groups.rs`, "Draws"; term in `GLOSSARY.md`).
Not the key-and-argument design below: tried first, groups by capped (drawn, left) counts
came out of one or two outcomes, because outs count cards in the prizes or being played
(Lunatone in the prizes still made Solrock and Basic Fighting Energy needed), 92 → 91
positions. Built instead, and told the owner after, not before (owner, 2026-12-03: keep it,
named line reuse):
- At the player's draw in the horizon's turn, each outcome first tries the sure lines found at
  earlier outcomes, through the engine's own checks (each command among the legal commands,
  each answer allowed), with its cards ordered so the cards the line names have the same ids.
  A line that goes through to the goal makes the outcome worth exactly 1, unsearched. Else the
  outcome is searched, and a sure line it has joins the kept ones (at most 16). Exact per
  outcome by the engine's checks, no argument about what a line reads; covers 1c's discards.
- Quick rejection: a line that plays a drawn card is skipped without calling the outcome when
  the outcome drew fewer of that print (618 of 978 failed tries on the test boards).
- Tests (`capped_groups.rs`): Lillie's after Fighting Gong, "Riolu in hand", 568 positions →
  90; with Ultra Ball (its line discards cards that differ between outcomes) 6,564 → 310; the
  plain search's odds in both. Loosening the final "goal holds" check fails both and the split
  test. The whole crate and the 812 kept comparisons pass.
- Node 44 (before the quick rejection): past 20M positions in 35 min at 9,410 positions/s,
  against about 33,000/s before; failed tries are the likely cost, not measured. Walking every
  outcome is not the fix for node 44.

**Next: a new ticket from the owner grill (2026-12-03)**, replacing items 1b to 3: thinning
before a shuffle-and-draw Supporter as a pruning rule, more draws dominating, and draws valued
by sure-out groups built from counts with closed-form chances (Ultra Ball by a count check;
a later draw such as Lunar Cycle grouped the same way). Line reuse stays as the fallback for
groups whose proof doesn't hold.

## What to build, in order

1. ◐ **Capped chance groups** (the ticket's "counts the goal can't tell apart capped" and
   "a draw after which the goal holds is one outcome worth 100%", made exact; owner and
   Claude, 2026-12-02). At a chance step of the player's cards (a draw, a `Prizes` chance):
   - Group the outcomes by the counts the goal and its outs can tell apart, capped (for "at
     least 1 Riolu": 0, or 1 and more). Each group's chance from the closed form (the sum of
     its members' multivariate hypergeometric chances, or directly).
   - Search one representative per group. Its value is the whole group's when it is
     provably the same for every member:
     - **the ceiling is 0** at the representative: every member has the same capped counts
       of the goal's cards, so every member's ceiling is 0 too;
     - **the representative reaches the goal for sure (1)** by a line that reads only
       grouped cards: the same commands and picks are legal in every member and end the
       same, since nothing in the line reads the cards the members differ by. "Reads": a
       command or pick that names a print, a filter a differing card passes, a count a
       differing card changes (a counted discard; a later draw, which is "only grouped
       cards" only if it is itself grouped the same way).
   - Otherwise (a value strictly between 0 and 1, or a sure line that read a differing
     card), split the group back into its members and search them as today.
   - Needs the line the representative reached 1 by: the search keeps the best command and
     picks (`best_command`, `best_picks`, as the line tree reads them); a check walks that
     line and says which cards it read.
   - The exactness argument written in the code, as `inert.rs` has; on/off tests against the
     plain search on the oracles, the tiny decks' brute force and the real nodes.
1a. ☑ **Draws to the hand** (slice 2), by line reuse (third session, above), not this key:
   members differ in the hand too; key both sides (drawn, left), and a line may play or
   discard only tracked or same-in-every-member cards.
1b. ☐ **A later draw grouped the same way** (owner: build later): a sure line through a draw
   whose own outcomes group alike, in place of splitting.
   - Today `sure_line_is_the_groups` walks one path and gives up at any `Pause::Chance`. A line
     through a draw is a tree: every outcome of the later draw needs its own sure line,
     checked the same way.
   - The later draw's pool differs between members only in untracked cards and in tracked
     ones above their caps, so its outcomes' chances differ by member. "Grouped the same way"
     has to mean each of its groups' chance is the same in every member (e.g. it reads only
     tracked counts below the cap), or that every outcome is sure in every member. Write the
     argument before the code.
   - A sum over a draw is 0.9999999999999999, not 1: it needs a tolerance (as the ceiling
     stop's `CEILING_SLACK`) with an argument that the group's value is still exact.
   - Test: the Lunar Cycle board in `capped_groups.rs` (a sure line through a later draw that
     must still split, since its members' draws differ) has to keep passing.
1c. ☐ **Discards of untracked cards by count** (owner: build later): Ultra Ball's cost paid
   with any untracked cards when every member has enough of them, with its own argument.
   - Only matters after a draw (slice 2): after a `Prizes` chance the hands are the same in
     every member.
   - Discard picks are `Pick::Card` ids, and a discard resolves with no choice when the hand
     holds no more than the count (`Effect::Discard`), so read the line's discards from the
     cards that moved, not from its picks.
   - The argument needs: every member's hand has at least as many untracked cards passing the
     discard's `Filter` as the line discards (count the hand before the draw plus the drawn
     untracked ones, which the key doesn't track today: add a count of untracked cards per
     discard filter to the key, or a floor); and nothing later reads which untracked cards
     went to the discard pile (no recovery such as Night Stretcher can take one, or the
     discarded cards' recovery filters are the same, as `inert.rs` splits classes by them).
   - Node 44 has many sure lines through Ultra Ball: measure how many groups split on it
     after slice 2 before building this.
2. ☐ **Measure node 44** after 1: positions, time, how many distinct Lillie's draws the turn
   reaches (each from a slightly different deck: which cards Ultra Ball discarded, whether
   Meowth ex was benched) and the positions each costs. Before Lillie's the hand can still
   be shuffled back, so inert classes are off there: the count of distinct draws is a
   multiplier no grouping after the draw touches.
3. ☐ **Thinning grouped by count**, if still needed (`docs/solver.md`): non-outs by zone,
   then deck counts capped by the searches left; with it, a search card no live draw or
   search can bring to the hand any more stops carrying a live filter.
4. If node 44 is still past about 10 s: bound pruning (ticket 29; ticket 28's ceiling gives
   each outcome an upper bound). Never an inexact merge.

## The example (node 26 of the Lucario sample, "Riolu", record index 25)

Fighting Gong is the player's first look at their deck, so its search opens with a `Prizes`
chance: which 6 of the unseen cards are prized. Today that chance lists every set of prints
that could be prized, **65,885 outcomes** (classes are off before the first search), and
plays each out (a few positions each with the hints).

For the goal only 2 outcomes matter, and their chances are hypergeometric: some Riolu is
still in the deck (Fighting Gong takes it: 100%), or all 3 are prized (the ceiling is 0:
0%). The owner asked: "Aren't there just 2? ... these outcomes and odds can be determined
with math, so why do positions need to be looked at?" That is the point of capped chance
groups: 2 representatives instead of 65,885 outcomes. (Node 26 needs ticket 31's ceiling
before the all-prized group can be 0.)

It helps node 44 too: at its Lillie's draw, 5,586 of the 6,329 outcomes come out 100%, many
by lines that use only outs and goal cards (Fighting Gong, Poké Pad or Ultra Ball for the
missing card), so they collapse into a few groups. The outcomes worth about 66% (Solrock and
an Energy drawn, no out: only Lunar Cycle's draw of 3 can help) still split, about 400
positions each; step 3 is for them.

## Pitfalls of the first session (read before starting)

- **Capping was dismissed on a wrong argument.** The first session reasoned that capped
  counts are exact only when the goal already holds right after the draw, and that those
  outcomes already cost one position each (early exit), so the gain would be small. It
  missed the generalization above (one representative per group, accepted when its value is
  provably the group's: ceiling 0, or a sure line that reads only grouped cards), which
  covers far more than "already holds". It then didn't say it had skipped a listed item.
- **Misled by where positions looked spent.** Instrumenting node 44 showed inert classes
  split by search filters no card could use any more, and searches trying "take nothing"
  first, so the session built those merges and the hints first (worth it, but secondary),
  and later described node 26's 65,885 outcomes as a new problem when they were exactly
  what this item was written for. Measure, then check each finding against the ticket's own
  list before choosing what to build.
- **"Every non-out one class" is not exact** (grill, 2026-12-02). Taking a goal card isn't
  always better than taking a non-out: for "Riolu and Lillie's Determination in hand" with
  Ultra Ball, Fighting Gong and Lunar Cycle, Ultra Ball on a Mega Lucario ex and Fighting
  Gong on Riolu thin two cards before Lunar Cycle draws, where Ultra Ball on Riolu leaves
  Fighting Gong nothing to thin. So which non-outs a search can take matters while a later
  draw can come (and a non-out taken can be a card for a counted cost such as Ultra Ball's).
  Thinning stays in; no setting turns it off (owner: a wanted feature, just not one that
  explodes the search).
- **Practical:** the plain search (`SpeedUps::NONE`) is the reference in every on/off test
  and blows up fast: keep test boards small (the first try with Switch in hand ran past 10
  minutes). Python edits on Windows wrote CRLF: use `newline=''`, then `cargo fmt`.
  Diagnostics: count outcomes and positions per big chance step in `Search::estimate`
  (temporary, never committed). `NODE=44 BUDGET=… cargo test --release --test
  solver_timing -- --ignored --nocapture`; long runs in the background with a log.

Exact only: each merge gets its "why it's exact" argument in the code and must give the same
odds as the plain search. Estimates stay the fallback.

**Seams:**
- solver: the same odds with the classes on and off over the oracle set, the real-node set
  and brute force on the tiny decks.
- solver: positions searched at a big chance step (the groups searched, not every outcome).
- timing: the real-node timing run (`solver_timing`, NODE=44), then through the page's
  runner (as tickets 11 and 20).

**Acceptance criteria:**

- [ ] Every oracle, real-node and brute-force test gives the same odds on and off.
- [ ] A test where a card looks like it can't matter but does (a discard cost, a trigger, a
      Stadium that changes a rule the outs read) keeps it apart; for capped groups, a sure
      line that reads a card the members differ by (a counted discard of a specific print, a
      second draw) splits the group.
- [ ] Capped chance groups: a chance whose groups are each 0 or a sure 1 is searched in one
      representative per group (node 26's Fighting Gong once ticket 31 lands: 2).
- Dropped (owner, 2026-12-03; 34 ends with the owner's review of node 44's draws instead):
  Node 44 "Solrock, Riolu" of the Lucario sample comes out exact (no "About") within about
      10 s on the owner's desktop; times written in `ROADMAP.md`. (Node 26 "Riolu" moved to
      exact deck knowledge, owner 2026-12-02: its Lillie's-first draw comes before the first
      deck search, where draws count by print.)
