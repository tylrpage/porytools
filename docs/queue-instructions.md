# porytools: instructions for a queued issue

Read by every unattended session the work queue starts (`tools/queue/`, config in
`queue.config.json`), after the generic rules in `tools/queue/queue-session-rules.md` and `tools/queue/ticket-rules.md`. `CLAUDE.md`
applies as always; this file says what changes when nobody is watching.

- **Building:** an issue is a ticket. Build it with the `tdd` skill at the seams the issue
  names, expected values from card text, rulings and real logs, never from the code. Card
  issues use the `card-file` skill; write the card files yourself (no `card-writer` agent).
- **Rulings:** follow `docs/rulings.md` (owner rulings, then the rulebook, then the
  compendium). A ruling one of them settles is not a question: cite the source in the card
  file. Park only when none settles it, quoting what each says.
- **Checks:** the stop hooks run `tsc`, `oxlint` and `clippy`. After changing Rust types run
  `cargo test` from `solver/` and `npm run wasm`. After `npm run cards`, run `cargo test`.
- **After a card file changes:** run
  `cargo test --test solver_speed_ups stale -- --ignored --nocapture` and list the stale
  wide-run games in your summary. Don't rerun them.
- **Long runs:** anything the specs say needs the owner's OK (an expectimax run over a
  minute, a bigger wide run) is a question, not a step: park with a time estimate.
- **Docs:** keep `GLOSSARY.md`, the specs and `docs/rulings.md` current as the
  issue's work lands, in the same commits (`ROADMAP.md` only if a milestone's status or plan
  changes). Don't edit the issue: the queue ticks its
  acceptance checkboxes when you report it built.
- **Public text:** your summary and question are posted on a public issue. Describe PTCG Live
  only by its observable behaviour and its logs.
- **Where you work:** in the queue worktree (your working directory), on branch `queue`. The
  runner rebases it onto `main` before you start and lands your commits after you finish;
  never touch `main` or the main folder, never make another worktree, and run no `queue.mjs`
  command that starts a run.
- **Not in a queued run:** `/code-review`, pushing, `/grill-me` (park a question instead).
