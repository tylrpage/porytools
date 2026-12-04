# 01: The site runs one search per goal, In hand / This turn only

**Blocked by:** none

**What to build:** the site gets ready for line rules (`docs/solver.md`, "Scope" and
"Running it"; [ADR 0004](../../adr/0004-line-rules-not-exhaustive-search.md)). The goal
builder offers only In hand and This turn. Goals of other kinds saved in a Study still open and
show, marked "Not available yet", with no run. Each goal runs in one Web Worker with Cancel; no
split across workers and no estimates ("About" is gone everywhere). Reaching the position cap
reads **"Too big for now"** (`docs/ux-guidelines.md`, "Analysis and Studies"). The outs are
still shown.

Until ticket 03 swaps it, the worker runs the reference search within the cap, so the site
always has an answer. The split and estimate machinery leaves the crate and the WASM build
too (owner, 2026-12-03): the reference tests don't need it; the expectimax itself stays.

**Seams:**
- page (fake worker): the builder's choices; a saved Next turn or In play goal shows "Not
  available yet"; a capped run shows "Too big for now"; no "About" anywhere.
- runner: one job is one worker call; Cancel stops it and the next job gets a fresh worker.
- solver: the reference tests still pass with the split and sampling gone.

**Acceptance criteria:**

- [ ] The builder offers In hand and This turn only.
- [ ] A Study with a Next turn goal and an In play goal opens; both show "Not available yet"
      and run nothing.
- [ ] A run past the cap shows "Too big for now"; no estimate is tried.
- [ ] One worker per goal, Cancel works; the split across workers is gone from the page and
      the crate (WASM `attempt`, `split`, `solve_leaf`, `combine`; sampling).
- [ ] The outs still show on every answer.
- [ ] `docs/replay-viewer.md` ("Running", "A result") says what the site does now.
