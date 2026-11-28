---
name: to-tickets
description: Break a milestone, spec, or the current conversation into tracer-bullet tickets, each declaring the tickets that block it, as one file per ticket under docs/tickets/ with status in ROADMAP.md.
disable-model-invocation: true
---

# To Tickets

Adapted from mattpocock/skills (MIT, see `../LICENSE-mattpocock-skills`).

Break a milestone, spec, or conversation into **tickets**: tracer-bullet vertical slices,
each declaring the tickets that **block** it. The owner calls this skill; it ends with a
breakdown the owner approved, written down.

## 1. Gather context

Work from the conversation. If the owner names a milestone (`M4`) or a spec, read its
`ROADMAP.md` section and the specs it links in full (`docs/*.md`, `docs/adr/`). Read
`GLOSSARY.md`: ticket titles and text use its terms and avoid the words under _Avoid_.

## 2. Explore the code

Look at the current state of the code the milestone touches. Look for prefactoring that makes
the work easier ("make the change easy, then make the easy change"); it becomes the first
tickets.

## 3. Draft vertical slices

Each ticket is a **tracer bullet**:

- It cuts a narrow but complete path through every layer it needs. In porytools the layers
  are typically: card data (`cards.json`) → Rust (engine, rules, card files, solver) → the
  record and fold → WASM → the page that shows it (replay viewer, odds, deck). Vertical, not
  one layer at a time: "setup through a first attack with a vanilla Pokémon, shown in the
  replay viewer" rather than "all of the step queue".
- When done, it can be demoed or checked on its own: a test passing on a real decklist or
  Live log, a record that plays in the replay viewer, a number on a page.
- It fits in one fresh context window (a session that has read only the ticket and the
  specs it links).
- Prefactoring comes first.
- Owner work is its own ticket marked **[owner]** or **[owner + me]**, as in `ROADMAP.md`:
  design and cross-check sessions, card-effect and UX reviews, anything only the owner can
  run. Tickets that need the owner's answer are blocked by it.

Give each ticket its **blocking edges**: the tickets that must be done before it can start.
A ticket with no blockers can start now. Only list real gates, so parallel work stays
possible (e.g. Rust solver work vs `web/`, per the parallel-sessions rules in `CLAUDE.md`).

**Wide refactors are the exception.** One mechanical change whose blast radius crosses the
whole codebase (retyping a shared Rust type that `ts-rs` exports to `web/`) can't land green
as one slice. Sequence it **expand–contract**: add the new form beside the old; migrate
callers in batches, each its own ticket blocked by the expand; then delete the old form in a
ticket blocked by every batch.

Name the **test seams** each ticket tests at (see the `tdd` skill), e.g. "engine: record +
command → actions or a rejection with a reason". Prefer seams the project already has and as
few as possible.

## 4. Quiz the owner

Present the breakdown as a numbered list. For each ticket:

- **Title**: short, in glossary terms
- **Blocked by**: ticket numbers, or none
- **Delivers**: the end-to-end behaviour it makes work
- **Seams**: where its tests go

Then ask, in the `grilling` round format (numbered, a recommendation each):

- Is the granularity right (too coarse / too fine)? Should any merge or split?
- Is each blocking edge a real gate?
- Are the seams the right ones?
- Any card or rule assumption in a ticket: state it and ask the owner to confirm, since
  the owner is the domain expert.

Iterate until the owner approves.

## 5. Write the tickets

- One file per ticket: `docs/tickets/<milestone>/<NN>-<slug>.md` (e.g.
  `docs/tickets/m4/03-first-attack.md`), numbered from `01` in dependency order, blockers
  first. One ticket per file, never a combined file.
- In `ROADMAP.md`, the milestone's list becomes one `☐` line per ticket, linking its file
  and naming its blockers. Status lives only in `ROADMAP.md` (`☐` / `◐` / `☑`), never in
  the ticket file, so it can't drift. Existing roadmap items the tickets replace are removed;
  done ones (`☑`) stay.
- Commit the tickets and the roadmap together.

Work the **frontier**: any ticket whose blockers are all `☑`.

Ticket file template:

```markdown
# <NN>: <Ticket title>

**Blocked by:** <numbers and titles>, or none

**What to build:** the end-to-end behaviour this ticket makes work, from the player's or
owner's side, not a layer-by-layer list. Link the spec sections it implements rather than
restating them.

**Seams:** where the tests go, and what each catches.

**Acceptance criteria:**

- [ ] Criterion 1 (checkable: a named test passes, a record plays, a page shows X)
- [ ] Criterion 2
```

Keep file paths and code out of tickets: they go stale, and the specs hold the design. The
exception is a snippet that states a decision more precisely than prose (a type shape, a
state machine), trimmed to the part that matters.
