# 07: Goals kept in the Study

**Blocked by:** 03 Notes on main-line nodes · 06 The Analysis tab

**What to build:** goals are part of the Study: kept, shared and rerun, never their
results. Spec: `docs/replay-viewer.md`, "The Analysis tab", "Running", "Goals and notes".

- Each goal is saved at its node with its horizon. Opening a Study reruns a goal only when
  you reach its node; results are kept until you leave the page, never saved. Card support
  changes since sharing are accepted.
- A goal card has **Edit** (reopens the builder; Find odds replaces it in place and reruns,
  keeping its note) and **Delete** (at once; asks first only if it has a note).
- A goal's note: a text box on its card, the same limit and count as 03's.
- Goal markers on the timeline and a goal icon on log entries; the icon jumps there and
  opens Analysis. At the bottom of the tab, "n more goals in this Study" as jump links.
- Which tab first (wide view): Log for an import or a Study with no goals; Analysis for New
  from a decklist or a Study with goals at its first node; after that the user's pick is
  remembered (browser storage, a convenience).

**Seams:**
- web: the Study round trip carries goals (with horizon and note).
- Replay page: rerun on reaching a node, edit, delete, markers, jump links, first tab.

**Acceptance criteria:**

- [ ] Copy Study → paste brings back every goal at its node; each reruns only when its node
      is shown.
- [ ] Edit replaces a goal in place and keeps its note; Delete asks only when there's a note.
- [ ] Timeline markers and log icons show where goals are; the icon opens Analysis there.
- [ ] "n more goals in this Study" lists the others and jumps to them.
- [ ] The first tab follows the rule above, then the user's pick.
