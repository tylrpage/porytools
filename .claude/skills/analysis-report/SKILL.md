---
name: analysis-report
description: Reproduce and fix a porytools Analysis report, the JSON a player copies with "Report issue" or "Copy error" (format porytools-feedback). Use when the owner pastes one, or a file holding one, to find what the solver did and fix it.
---

# Fixing an Analysis report

A report is the JSON the Analysis tab copies (`web/src/replay/feedback.ts`): "Report issue"
(the answer and the player's text) or "Copy error" (an `"error"` field and no answer). Both
carry the goal, the node and the Study code, so the game can be reproduced exactly.

**Read its `"solver"` section first** (`docs/solver.md`, "The report's solver section"; older
reports lack it). An answer's has each draw on the tree: the line to it, its harmless cards
and harmless stack, and every group (before the tree merges them) with its chance, odds,
the cards it counts apart, its example hand and its `source` (the line rules that proposed
its line, or why it's unreached: `refused`, `ceiling`). An error's has the harmless stack
where it was raised and, for `NotExact`, the card and the draw. That often names the cause
before anything is run. A big section is trimmed (40 draws, each draw's 20 likeliest groups,
`groupsLeft`/`drawsLeft` say what's missing); `tests/report.rs` prints it all.

## 1. Reproduce it

1. **Save the report** as a file in the scratchpad (`<slug>.json`), unless the owner gave a
   path. A pasted report is usually still on the clipboard: save it with PowerShell
   (`Get-Clipboard -Raw | Out-File -Encoding utf8 -NoNewline <path>`) and check it's the same
   report (its `node` and `feedback` match), rather than writing the long Study code back out.
   Only when the clipboard holds something else, write the file yourself, copying the `study`
   string exactly: if the script says the Study doesn't decode, the copy is off.
2. **Make the job file.** From `web/`, with the WASM current (`npm run wasm` if Rust changed
   since it was built):
   `node scripts/repro/repro.ts <report.json>`
   It decodes the Study, builds the job the Replay page sends the solver (the page's own code,
   `src/replay/goalJob.ts`), writes `<slug>.job.json` beside the report, and reruns it in
   WASM at the report's thinning level (its goal's `thinning`; a report from before the
   option ran at "All thinning", `docs/solver.md`, "The thinning option"). It prints the
   report's result ("Then") and today's ("Now"), then the report's solver section and today's. "Same: no" on a fresh main means someone already fixed it: check the
   line before working on it.
3. **Read the tree.** From `solver/`:
   `REPORT=<job.json> cargo test --release --test report -- --ignored --nocapture`
   It prints what the report said, today's odds, outs, "not considered", and the line tree:
   every command and choice by card name, each option's odds, and each draw group's chance,
   odds, outs, `groups` merged, thinning count, example hand and the deck's size after it;
   then today's solver section (each draw's groups and sources, or an error's stack).
   Don't write a throwaway debug test for what this already prints. Add to
   `tests/common/report.rs` instead, so the next report gets it too.
   For how the solver got there (each draw's groups and chances, the harmless stack, the card
   a draw splits, and where a `NotExact`, a refusal or a skip is raised, with the line so
   far), add `--features trace`:
   `REPORT=<job.json> cargo test --release --features trace --test report -- --ignored --nocapture`
   (`docs/solver.md`, "Tracing a line"). Use it instead of adding `eprintln!`s by hand; a
   step it doesn't print yet gets a `trace!` in the solver, kept for next time.
4. **On older code** (to see whether a change caused it), use a detached worktree with its
   own `CARGO_TARGET_DIR`: sharing `solver/target` with main leaves stale builds behind.
   Copy `tests/report.rs` and `tests/common/report.rs` in, and drop fields the old code
   lacks.

## 2. Sort it

Each kind has its own fix and test seam:

- **Engine refusal or error** ("the engine refused a step of the line…"): a line rule
  answered a choice or played a command the engine rejects. Find the rule in
  `solver/src/solver/rules.rs` (the `answer` family for choices).
- **Missed line**: the player names a better line (`docs/solver.md`, "Missed lines"). Check
  the outs and "not considered" first: a card the line never plays may be unsupported, or
  have a card file no rule classifies. A missed line is fixed by a new or wider line rule,
  never a special case.
- **Unsupported card**: a card the report needs has no card file. Hand it to the
  `card-writer` agent, or use the `card-file` skill if it needs a new DSL word.
- **Label or display**: the odds are right but the tree reads wrong (group names, merged
  groups, order). The fix is in the tree's construction or `web/src/replay/`.
- **Ruling question**: the right play depends on card text or rules the general rules
  don't settle. Ask the owner; don't guess. Don't ask what the general rules already settle.

Tell the owner which kind it is, and the cause, before a fix that changes a rule.

## 3. Fix it, test first

Use the `tdd` skill. Expected values come from the player's feedback, card text, rulings and
closed forms, never from the code's output.

- **The report as a regression test:** copy the report and its job into
  `solver/tests/fixtures/reports/` (`<game>-node-<n>-<what>.json` and `.job.json`) and add a
  test to `solver/tests/report.rs` with `Report::load`, the way
  `lucario_node_67_plays_air_balloon_and_gravity_mountain_before_lillies` does. Assert what
  the fix is about (a play made, odds within a closed form), not the whole tree.
- **A rule change** also gets a small board in `solver/src/solver/tests/` with a closed-form
  expected value (see `line_rules.rs`), since the real game's odds are hard to check by hand.
- If the record format changes and a job file stops loading, rerun the script on the report
  beside it.

## 4. Land it

- Before the first edit, `git status` and ListAgents (`docs/parallel-sessions.md`): a busy
  peer session or changes this session didn't make mean a worktree.
- Before landing, check whether `main` moved; rebase and rerun the checks if it did.
- After a Rust change, `npm run wasm` in the main folder's `web/` so the owner's site has it,
  then tell the owner the report's result now.
- Update `docs/solver.md` when a rule changes, in the same commit.
