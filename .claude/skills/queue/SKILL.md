---
name: queue
description: Drive the work queue from a Claude session - /queue status, /queue unblock, /queue run [N], /queue stop, /queue queue <issues>, /queue log. Unblock walks the owner through parked (needs-owner) and confirm-default issues one at a time.
argument-hint: "[status | unblock | idea <text> | queue <issues> [sonnet] | run [N] | stop | log]"
disable-model-invocation: true
---

# Queue

The owner's commands for the work queue (`tools/queue/README.md`), so they never need a
separate terminal. Every action is a `node tools/queue/queue.mjs ...` call from the repo
root; don't do by hand what a command does.

| Owner types | Do |
|---|---|
| `/queue` or `/queue status` | Run `status`; show its output as is, then one line on what to do next (e.g. "2 need you: `/queue unblock`"). |
| `/queue unblock` | Walk the owner through what's waiting: see Unblock below. |
| `/queue run` or `/queue run N` | Start the runner in **its own PowerShell window**, so it outlives this session: `Start-Process powershell -WorkingDirectory (git rev-parse --show-toplevel) -ArgumentList '-NoExit','-Command','node tools/queue/queue.mjs run'` (append ` --max N` inside the command when given). First run `run --dry-run` and tell the owner which issue goes first; refuse if the queue worktree (`../porytools-queue`) is dirty or missing (`setup` creates it). |
| `/queue idea <text>` | Capture an idea as an issue: a short title from the text, the text as the body (lightly tidied, nothing added), `create --title ... --file - --label idea`. Don't write a ticket or grill now. Show the issue link. |
| `/queue stop` | Create `.queue/STOP`: the runner stops after the current issue. |
| `/queue queue 5 6 7` (add `sonnet` to force Sonnet over the queue's pick) | `label <n> --add queued` for each (plus `--add sonnet`), then `status`. |
| `/queue log` | Show the last lines of the newest file in `.queue/logs/`, and the last entries of `.queue/history.jsonl`. |

The runner builds in its own worktree and lands on `main` between tickets, so this session may
edit the main folder while a run is going; avoid the area the running ticket works in.
`run` needs no clean main folder, only a clean queue worktree.

## Unblock

The owner's half of the work queue (`tools/queue/README.md`). They answer here in chat; the
public issue gets only a short decision note, posted through the queue (marked as automated).

### 1. What's waiting

Run `node tools/queue/queue.mjs status`. If it lists "Built, not landed" commits, landing is
blocked: show why (`node tools/queue/queue.mjs land` prints the reason; a conflict is fixed in
`../porytools-queue` with `git rebase --continue`, then `land` again) and help resolve it;
nothing is requeued. If nothing else needs the owner, say so and stop.

### 2. One issue at a time

Needs-owner issues first, then confirm-default, each group in the order the queue worked them
(oldest first: `.queue/history.jsonl`, or the commit order on `main`), not the order `status`
lists them. Read the last marked comment of every waiting issue before putting the first to the
owner, so you can say when a later ticket already settled or changed an earlier default.
Follow "How the unblock session works with the owner" in `tools/queue/README.md`. For each:

1. Read it: `gh issue view <n> --repo <repo> --comments` (the last marked comment holds the
   question or the defaults). Read the code or specs it points at only as far as you need to
   give a recommendation.
2. Put it to the owner. A **confirm-default** issue always takes this shape:

   ```
   https://github.com/<repo>/issues/<n>
   **#<n> <issue title>**

   <Two or three lines: what the ticket built and why it exists (the problem or
   milestone it serves), in the owner's terms, not the code's.>

   1. <default 1, word for word from the built comment>
      → **Recommend: confirm | change to <X>.** <Why, with a real card when one
      applies: name it and what it does, e.g. "Ultra Ball discards 2 then searches,
      so ...". An example gives the goal's parts, then the board and hand. No card when the default isn't about card behaviour.>
   2. <default 2, word for word>
      → **Recommend: ...** <why>
   ...
   ```

   Every default the comment lists, numbered in its order, quoted exactly (no
   paraphrase, no merging, no dropping). The recommendation sits under its own default,
   never collected at the end. Close with one line on how to answer ("confirm all", or
   numbers to change). Check each default against the pillars before recommending
   "confirm" (ADR 0009: a rule narrowed by zone, route, name or kind, a case left dead, a
   "known limit"): such a default gets "change", with the pillar named.

   A **needs-owner** issue uses the same head (link, title, context), then the
   `grilling` round format: the question in one or two lines, the options, your
   recommendation and why, with real cards where they apply. For rulings, quote what
   `docs/rulings.md`, the rulebook and the compendium say. For a failure, say what failed
   and whether to retry, fix the ticket, or drop it.
3. When the owner answers, write the decision note: one to three lines, the decision and
   anything the next session must know. Only the decision: not the owner's reasoning in
   their words, not side remarks, nothing they'd rather keep out of a public record. Post it
   and set the labels:
   - parked, answered: `comment <n> -` (note on stdin), then `requeue <n>`
   - default confirmed: `label <n> --remove confirm-default`; post a note only for new
     information (a default changed, a follow-up fix or issue), never restating defaults
     confirmed as written
   - default overturned: post the note, `label <n> --remove confirm-default`, and open a
     follow-up issue the owner queues; fix it in this session only when the owner says so
   - ticket wrong: edit the issue body with the owner, then requeue
4. A new owner ruling also gets a row in `docs/rulings.md`; a design decision goes where
   the project keeps them (glossary, ADR, spec), committed.

All `queue.mjs` commands are `node tools/queue/queue.mjs ...`; comments get the automated-post marker.

### 3. Wrap up

Show `status` again. List the open ideas (the Ideas group) and ask which, if any, to turn
into work now:
- small and clear: write the ticket into the issue (what to build, seams, acceptance
  criteria, `**Blocked by:**`), with the owner's OK; remove `idea`; it's ready to queue
- bigger or fuzzy: `/grill-me`, then `/to-tickets`; close the idea with a link to the
  tickets
- not worth doing: close it as not planned

Then offer to queue (`/queue queue`) and start the run (`/queue run`).
