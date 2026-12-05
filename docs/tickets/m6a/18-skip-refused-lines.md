# 18: A line the engine refuses is skipped, not the whole analysis

**Blocked by:** none

**Why:** a Copy-error report (2026-12-05, Lucario node 26, `solver/tests/fixtures/reports/
lucario-node-26-ultra-ball-prizes.json`) failed the whole analysis because one draw group had
chance 0 (more MEG-116 prized than the record allows) and the engine refused its example hand.
Fixed at the source (`Draw::groups` skips count vectors with chance 0, commit 176e649), but a
sweep of the line rules over every turn node of the 24 imported Live games
(`solver/tests/solver_no_refusals.rs`, not yet in CI) finds other errors (below). Fixing each
refusal by hand as players report it is whack-a-mole that grows with every card and goal kind.

**The sweep's first run** (2026-12-05, before 18; 36 min in release for both caps, about
14,000 runs a cap): no engine refusals left after the source fix. What it found, at the page's
cap: setup nodes the sweep shouldn't have asked (its filter, fixed); about 60 `NotExact` ("X's
draw counts Hariyama apart from cards an earlier draw counted with it as harmless": Lillie's
Determination and others, mostly the Lucario games), which stay errors under 18 and are
missing exactness cases to fix; and one engine stop, alakazam-gengar node 158 with Enriching
Energy goals, "player 0's deck pool is empty", a zero state of its own (an effect reaching
into an empty unknown deck) to fix in the engine or to skip like a refusal. So the sweep in
CI passes only once those are fixed or allowed; decide which when building 18.

**Why skipping is sound:** a line's odds are exact for that line, and the answer is the best
line proposed. Dropping a line can only lower the answer, never over-claim; at worst the
dropped line was the best, which is a missed line (ADR 0004), already an accepted, tracked
outcome. A draw group with chance 0 adds nothing, so skipping it loses nothing.

**What to build:**
- **Zero-chance groups:** `groups_of` skips any group with chance 0 (a guard beside the source
  fix), silently: nothing to report.
- **Refused lines:** when the engine refuses a step of a line (a command, a choice's answer:
  too few picks, no options, not an option; a draw group's example hand), that line is
  dropped and the analysis carries on with the other options and groups. A group left with no
  line is unreached (worth 0, a lower bound). Each skip is recorded on the answer: the card,
  the step, the engine's reason (what `SolveError::Refused` carries today), deduplicated.
- **Still errors:** every line refused at the root (0% would be a false answer); `NotExact`
  (skipping could make the odds wrong, not just low); `TooBig` as today.
- **The warning to the player:** when an answer has skips, the analysis shows a quiet note by
  the odds, e.g. "1 line couldn't be checked: the odds may be low", with the skips in the
  "Report issue" JSON (`web/src/replay/feedback.ts`) so a report carries them. Follow
  `docs/ux-guidelines.md` (wording and placement settled with the owner).
- **CI stops new ones:** the sweep (`solver_no_refusals.rs`) runs in CI within a small cap and
  fails on any skip or error other than Too big, so new cards and goals hit refusals in tests,
  not in front of players. Its page-cap run stays by hand (`#[ignore]`).
- **Docs:** `docs/solver.md` reverses "a step the engine refuses is an error ... never a
  value" (Line rules, `play_step`; Draw groups, "The line of a group"); `GLOSSARY.md` gets the
  term for a skipped line.

**ADR:** write ADR 0007 "A refused line is skipped, not an error": the soundness argument
above, what stays an error, and that skips are reported to the player and failed in CI.

**Grill:** optional, short (me: not needed for the design, which this ticket settles). Owner
calls to make before or while building, with my defaults:
1. The warning's wording and place (default: one muted line under the odds, "1 line couldn't
   be checked: the odds may be low", no details on the page).
2. The glossary term (default: **skipped line**).
3. Whether a skipped line shows in the line tree (default: no; only the note and the report).

**Seams:**
- solver: the Lucario node 26 report answers with odds and no skips (the source fix); a small
  board where a rule's answer has too few picks answers with the other line's exact odds and
  one skip naming the card and step; a board where the only line is refused is still an
  error.
- web: an answer with a skip shows the note, and "Report issue" carries the skips.
- sweep: `solver_no_refusals.rs` passes in CI with every imported game.

**Acceptance criteria:**

- [ ] A draw group with chance 0 is skipped wherever groups are played.
- [ ] A refused step drops its line; the analysis carries on and records the skip (card,
      step, reason).
- [ ] Every line refused at the root, `NotExact` and `TooBig` stay errors.
- [ ] The page shows the warning when an answer has skips; the report JSON carries them.
- [ ] The sweep runs in CI and fails on any skip or error other than Too big.
- [ ] ADR 0007 written; `docs/solver.md` and `GLOSSARY.md` updated.
