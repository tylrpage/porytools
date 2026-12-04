# 07: The line tree from the solver: options and draw groups as pickers

**Blocked by:** 04 Shuffle-and-draw Supporter, split into draw groups

**What to build:** the line tree as the grill settled it. Spec: `docs/solver.md`, "The line
tree"; `docs/ux-guidelines.md`, "Analysis and Studies"; `docs/replay-viewer.md`, "The line
tree". The tree's shape changes: a decision carries every option a rule offered with its odds,
a chance step carries its draw groups (named by their outs, each with its chance, its odds
after and one example hand). The page shows one line at a time, never nested: rows top to
bottom, one action each in its log sentence; a decision with options and a chance step are
pickers; picking another rewrites the rows below. The default line: the best option, and at
each chance step the likeliest group that can still reach the goal. "No outs" ends the line.
Opening the line on the board deals one concrete hand per group picked. The options rule 3
and rule 7 already value (a search played first or kept; each shuffle-and-draw Supporter,
from the hand or picked by a search: Lillie's Determination and Judge both shown with their
odds, owner 2026-12-03) are pickers.

**Seams:**
- solver: the tree for node 26: options with odds, groups with chances summing to 1.
- page: the default line; a picker rewrites the rows below; a choice that exists only under
  one option appears only then; opening a line plays it as a branch.

**Acceptance criteria:**

- [x] Node 26's tree shows its options and groups with odds, the best first (node 44's: node 26
      moved to 09, before the first deck search).
- [x] The default line follows the best option and the likeliest group that can still reach
      the goal.
- [x] Picking another group or option rewrites the rows below at once (no rerun).
- [x] Opening a line on the board deals one hand per group, as a temporary branch.
- [x] No nesting; fits a phone.
- [x] Every step of a line is shown, even one with nothing to choose (Lunar Cycle's discard
      with one Basic Fighting Energy in hand), and an option nested under another names its
      parent ("Judge: Ultra Ball played before the shuffle"). From 06's review: node 44's
      printed table shows neither.
