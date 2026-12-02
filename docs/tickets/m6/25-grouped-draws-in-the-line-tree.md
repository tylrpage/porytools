# 25: Grouped draws in the line tree

**Blocked by:** 23 Goal-aware chance steps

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
