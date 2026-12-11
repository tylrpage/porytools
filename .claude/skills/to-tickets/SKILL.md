---
name: to-tickets
description: Break a milestone, spec, or the current conversation into tracer-bullet tickets, each declaring the tickets that block it, as GitHub issues (the work queue).
disable-model-invocation: true
---

# To Tickets

Adapted from mattpocock/skills (MIT, see `../LICENSE-mattpocock-skills`).

Break a milestone, spec, or conversation into **tickets**: tracer-bullet vertical slices,
each declaring the tickets that **block** it. The owner calls this skill; it ends with a
breakdown the owner approved, written down.

## 1. Gather context

Work from the conversation. If the owner names a milestone (`M4`) or a spec, read its
`ROADMAP.md` section, its open issues, and the specs it links in full (`docs/*.md`, `docs/adr/`). Read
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
- Owner work is its own ticket marked **[owner]** or **[owner + me]**:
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

**Solver tickets follow the pillars** (`docs/adr/0009-solver-pillars.md`). Word what to build
as the general rule (the kind of fact and what an effect does), with cards only as examples,
and give seams with more than one card or goal. Add the acceptance criterion "The built comment
gives each new condition's "read from" line (engine on this board, card file by DSL word, or
by kind) and the existing rules that answer the same question". If a slice can only be written
as a per-card or per-goal case, put that to the owner in the quiz before writing it.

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

Tickets are GitHub issues on the repo (the work queue, `tools/queue/README.md`), created as
the queue's bot:

```sh
node tools/queue/queue.mjs create --title "M6b 02: <title>" --milestone M6b --file body.md
```

- Create them in dependency order, blockers first, so each body can name its blockers by
  issue number: `**Blocked by:** #12, #14` (or `none`). The queue reads that line.
- Title: `<milestone> <NN>: <title>`, numbered in dependency order: from `01` in a new
  milestone, else on from the milestone's highest number. List its issues (open and closed)
  right before creating, since another session may have just added some. Owner tickets
  start with `[owner] `.
- Don't queue them: the owner adds `queued` when they're ready to run. The queue picks each
  one's model from the ticket, so a ticket never names a model.
- `ROADMAP.md` holds no tickets: touch it only if the breakdown changes a milestone's plan
  or status (a roadmap item now ticketed comes off its list), and commit that.

Work the **frontier**: any ticket whose blockers are all closed or `built`.

Issue body template (the title is the issue's title, not a heading):

```markdown
**Blocked by:** #<issue>, #<issue>, or none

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
