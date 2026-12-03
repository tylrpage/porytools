# 25: Grouped draws in the line tree

**Blocked by:** 34 Sure-out groups, then the later draw. Its rows follow the sure-out groups
the search counts ("Riolu, and a search for Solrock"), not each combination of outs; the
wording below is updated when it starts (owner, 2026-12-03).

**Before starting:** ask the owner the two open questions under "From ticket 23" below, and
build only once they're answered.

**What to build:** a chance step counted by its outs reads by its outs in the line tree:
"Riolu · 38% · then 100%", "Ultra Ball, no Riolu or Poké Pad · 23% · then 99%", "Ultra Ball
and Poké Pad, no Riolu · 6% · then 99%", and "No outs" in place of "Anything else". One row
per outcome class as the search counts it: each combination of outs is its own row, never
merged for display (owner, 2026-12-02); only the outcomes with no way merge, into "No outs". Showing a branch on the board deals one concrete draw of its
class, so the line still opens as a real branch of the record. Spec: `docs/solver.md`, "The
line tree"; `docs/replay-viewer.md`, "The line tree"; `docs/ux-guidelines.md`, "Trees open
along the likeliest path".

**Seams:**
- solver: every line of a grouped tree passes the engine's check; chances still sum to 1.
- page: the row wording and opening a grouped branch on the board.

**Acceptance criteria:**

- [ ] Node 26 of the Lucario sample shows rows named by outs, one per outcome class (Ultra
      Ball and Poké Pad on separate rows unless drawn together), "No outs" last.
- [ ] Opening a grouped branch shows a concrete draw of that class on the board.
- [ ] Every line of the tree on the real nodes passes the engine's check.

## From ticket 23 (2026-12-03)

What capped chance groups (`solver/src/solver/groups.rs`, ticket 23 slice 1) mean for this
ticket:

1. **Prizes steps, not only draws.** Fighting Gong's first deck search opens with a `Prizes`
   chance, grouped by the copies left in the deck, not by cards drawn. Its rows read by what
   is left: "A Riolu left in the deck · 99.x% · then 100%", "Every Riolu prized · 0.x%". The
   wording rules need a prizes case beside the draw case.
2. **Groups are keyed by outs and needed cards too**, not only the goal's cards (each capped
   at 1), so node 26 with Fighting Gong played has 25 groups (117,719 outcomes), most at 100%
   with the same line.
3. **A group can split back into its members** when the representative's value isn't
   provably the group's (a value between 0 and 1, or a sure line that read a card the
   members differ by). Its members then have different values and lines.
4. **Only an accepted group's line plays in every member.** Dealing "one concrete draw of
   its class" is safe for an accepted group (the representative's line). A split group's
   concrete draw needs its own line.
5. **The tree can't see the groups yet.** They exist only inside the search's chance step
   (`Search::grouped`), and members' values aren't stored: the tree must get the groups from
   the search, or rebuild them with the same key. Today the tree values every outcome one by
   one, so at node 26 with Fighting Gong played the leaf costs about 240k positions where the
   search alone costs about 75.
6. **Node 26 as a whole is ticket 32's** (its Lillie's-first draw is 1.58M outcomes by print,
   before the prizes are known). What can be checked here is node 26 with Fighting Gong
   played (`solver/tests/solver_capped_groups.rs` opens it as a leaf).

**Open questions for the owner (ask when this ticket starts):**
- With 25 groups at node 26, most at 100% with the same line: one row per group, as "never
  merged for display" says, or merge rows that share a value and a line?
- A group that splits into its members: one row per member (back to listing sets of prints),
  or one row with the average value?
