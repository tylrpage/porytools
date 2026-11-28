# 17: Card authoring skill

**Blocked by:** 06–15 (every card ticket and the generator)

**What to build:** once the DSL has settled over the first cards, a project skill in
`.claude/skills/` for writing card files: the DSL's shape, the per-card test, expected
values from card text and rulings (never from the code), the review rules (draft until the
owner verifies), the state and query registry in `docs/game-format.md` (add a row when a
card needs a new query), and a checklist. Lean and project-specific.

**Seams:** none (documentation).

**Acceptance criteria:**

- [ ] A fresh session that reads only the skill writes one new card file (from the top of
      the meta ranking) whose tests pass.
- [ ] `CLAUDE.md` points to the skill.
