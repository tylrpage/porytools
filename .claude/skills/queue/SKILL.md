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
2. Put it to the owner in the `grilling` round format, headed by the issue's link
   (`https://github.com/<repo>/issues/<n>`) so they can cross-reference it: the question in one or two lines,
   the options, your recommendation and why. For rulings, quote what `docs/rulings.md`, the
   rulebook and the compendium say. For a failure, say what failed and whether to retry,
   fix the ticket, or drop it.
3. When the owner answers, write the decision note: one to three lines, the decision and
   anything the next session must know. Only the decision: not the owner's reasoning in
   their words, not side remarks, nothing they'd rather keep out of a public record. Post it
   and set the labels:
   - parked, answered: `comment <n> -` (note on stdin), then `requeue <n>`
   - default confirmed: `label <n> --remove confirm-default`; post a note only for new
     information (a default changed, a follow-up fix or issue), never restating defaults
     confirmed as written
   - default overturned: post the note, `label <n> --remove confirm-default`, and either
     fix it now (small) or open a follow-up issue the owner queues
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
