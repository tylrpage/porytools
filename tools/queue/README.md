# The work queue

Batch the owner's time: in a work block the owner grills, writes tickets as GitHub issues,
queues them and answers what's waiting; then steps away while the queue builds the queued
issues one at a time, each in a fresh headless Claude session. A session that hits a call
only the owner can make parks the issue with a question and the queue moves on.

Generic: nothing here is porytools-specific. A repo uses it with a `queue.config.json` at its
root and a project instructions file (porytools: `docs/queue-instructions.md`).

## States (labels)

| Label | Meaning | Set by |
|---|---|---|
| `queued` | Ready: build it when its blockers are met | owner |
| `in-progress` | A session is on it | queue |
| `built` | Built and committed on the branch; `Fixes #N` closes it when the owner pushes | queue |
| `confirm-default` | Built, but with small calls taken by default: the owner confirms | queue |
| `needs-owner` | Parked with a question, or failed | queue |
| `idea` | An idea, not a ticket yet: never run, even if queued | owner (`/queue idea`, or the GitHub app) |
| `sonnet` (model labels) | Run this issue on that model instead of the one the queue picks | owner |

**Model:** before each issue the runner asks a cheap model (`modelChoice.classifier`, Sonnet)
to pick one of `modelChoice.models` from the ticket and `modelChoice.rules`: one `claude -p`
call from the temp folder, a few seconds. A model label overrides it; if the call fails or
answers off-list, the config's `model`. The run prints the pick and why.

**Blockers:** a line `**Blocked by:** #12, #14` in the issue body. A blocker is met when its
issue is closed or `built`. Issues run in number order among those whose blockers are met.

**Trust:** the repo is public. The queue only runs issues opened by an owner or the posting
account, and passes only their comments to the session. Sessions start without the bot's token in
their environment. On a personal repo the bot is a write collaborator, so its token could
push: protect the branch with a ruleset (restrict updates and force pushes, bypass for the
Repository admin role) so only the owner can push.

## Commands

**Identity** (`identity` in `queue.config.json`):
- `"owner"` (porytools today, while its bot account is under GitHub review): GitHub calls use
  the owner's own `gh` login.
- `"bot"`: calls use a separate account's token from the env var `botTokenEnv` names
  (`QUEUE_GH_TOKEN`), never the owner's own login.

Either way **every comment the queue posts starts with the `marker` line** ("🤖 Claude (work
queue): automated post, not written by the owner."), and every issue it creates ends with a
footer saying so; sessions see marked comments labeled as automated. Label changes can't carry
a marker: under the owner identity they show as the owner's in the issue's timeline.

```sh
node tools/queue/queue.mjs setup          # create the labels (once per repo)
node tools/queue/queue.mjs status         # what needs you, queued, built, unpushed
node tools/queue/queue.mjs run            # work the queue until nothing is runnable
node tools/queue/queue.mjs run --max 1    # just the next issue
node tools/queue/queue.mjs run --dry-run  # show the next issue's prompt, run nothing
node tools/queue/queue.mjs requeue 42     # needs-owner -> queued (after answering)
node tools/queue/queue.mjs create --title "M7 01: ..." --milestone M7 --file body.md
node tools/queue/queue.mjs edit 42 --file body.md [--title T]   # rewrite the body (idea -> ticket)
node tools/queue/queue.mjs close 42 [--not-planned]   # an idea only: tickets cover it, or it's dropped
node tools/queue/queue.mjs view 42            # the issue and its trusted comments
node tools/queue/queue.mjs tick 42 [--except text]   # tick acceptance boxes (all, or all but some)
node tools/queue/queue.mjs comment 42 note.md
node tools/queue/queue.mjs label 42 --add queued --remove needs-owner
```

To stop after the current issue: create `.queue/STOP`. Each session's output is logged in
`.queue/logs/`, and every run is appended to `.queue/history.jsonl` (both git-ignored).

## A run

1. Refuses to start if another run is going (`.queue/run.lock` holds its process id; a lock
   left by a killed run is ignored), off the configured branch, or with uncommitted changes.
2. Picks the next runnable issue, labels it `in-progress`, and starts
   `claude -p --permission-mode auto` with `ticket-rules.md`, `queue-session-rules.md`, the project instructions, the
   issue and its trusted comments.
3. The session builds and commits (`Fixes #N`), never pushes, never touches GitHub, and
   writes a result file: `built`, `parked` with a question, or `failed`.
4. The queue posts the result as a marked comment, ticks the issue's checkboxes when built, and
   sets the labels. If the session left uncommitted changes the queue stops, so the next
   issue never starts on a dirty tree.

Sessions never touch the main folder: they build in the queue worktree (below), so the owner
keeps working on `main` meanwhile. Avoiding the same area as a running ticket (the solver
above all) is a norm, not something enforced. `queue.mjs running` tells status and stop
whether a run is going.

## The queue worktree

Each session builds in `../porytools-queue` on branch `queue` (`worktree` in
`queue.config.json`), so the main folder can be dirty or on another branch. `queue.mjs setup` creates it (and does nothing if it's there): the git
worktree, `npm install`, `npm run wasm`, with cargo pointed at the main folder's
`solver/target` (`CARGO_TARGET_DIR`) so dependency builds are shared and two cargo runs wait
on the build lock. Cold setup took **1.2 min** on the owner's PC (cargo deps already cached
by the main folder's target). The session's result file lives in the worktree's `.queue/`;
the run lock, logs and history stay in the main folder's.

**Landing.** Before each ticket the runner rebases `queue` onto `main`, so tickets build on
the owner's manual commits. After each built ticket it rebases again and fast-forwards `main`
(no merge commit) when the main folder is on `main`. When it can't, the ticket's comment says
"built, not landed" and why: a rebase conflict (aborted, worktree clean at its previous tip),
the main folder on another branch, or its uncommitted edits overlapping the incoming files
(git refuses; nothing is lost). The run then keeps going **stacked**: no more rebasing or
landing, each ticket builds on top of `queue`. `status` lists "Built, not landed" commits
(by their `Fixes #N` line); `queue.mjs land` retries, rebasing the stack onto `main` and
fast-forwarding, and stops at a conflict for the owner to fix in the worktree
(`git rebase --continue`, then `land`). No checks re-run after a rebase: CI before the push
is the net. Nothing is pushed.

Tests (throwaway repos): `node --test tools/queue/worktree.test.mjs tools/queue/land.test.mjs`;
unit: `node --test tools/queue/tick.test.mjs tools/queue/model.test.mjs`.

## Rules files

- `ticket-rules.md`: how any session, interactive or queued, works a ticket (tickets only
  through `queue.mjs`, the `Fixes #N` condition, ticking boxes). The `ticket` skill
  (`.claude/skills/ticket/`) points interactive sessions at it.
- `queue-session-rules.md`: only for the headless sessions the runner starts (unattended,
  parking, the result file). Both are put in a queued session's prompt.

The `queue` and `ticket` skills live in `.claude/skills/` only so Claude Code finds them; they
belong to this system and should be bundled if it is ever packaged as a plugin.

## From a Claude session

`/queue status`, `/queue run [N]` (opens the runner in its own PowerShell window, so it keeps
going after Claude closes), `/queue stop`, `/queue queue <issues>`, `/queue log`
(`.claude/skills/queue/`). Or any command directly with `!`: `! node tools/queue/queue.mjs status`.

## Unblocking

In a work block, `/queue unblock` walks through `needs-owner` and `confirm-default` issues: the
owner answers in chat; the session posts a short, marked decision note and requeues. The
owner can also just comment on the issue and run `requeue`: the next session reads the
comment.

How the unblock session works with the owner:
- Every issue in one shape (the template is in the `queue` skill's Unblock step 2): its
  link, its title, two or three lines on what the ticket does and why it exists, then the
  defaults as a numbered list, each with its recommendation and why right under it, using
  real cards where they apply.
- Before recommending "confirm", check the default against the pillars (ADR 0009): does it
  narrow a rule by a card's zone, route, name or kind, leave a case dead, or call a gap a
  "known limit"? Then recommend changing it, name the pillar, and propose the general rule.
- An example states the goal with its parts, then the board and hand, then what the line
  does ("Goal: Riolu in play and Mega Lucario ex in play. One Riolu in play, ..."). Without
  the goal the owner can't judge whether a play helps.
- A follow-up (an overturned default, a fix, a new rule) becomes a new issue for the queue,
  written with the owner's OK, and the session goes on to the next waiting issue. Build it in
  the unblock session only when the owner says so: they would rather keep unblocking while
  the queue gets to it.
- When the owner asks for a change to how the queue or the unblock session works, write it
  here (and in the `queue` skill when its steps change), not to memory.
- Show every default the built comment lists, word for word; don't filter or paraphrase
  them. (Leaving out settled points is the queue session's job: `queue-session-rules.md`.)
- Confirm only what the owner explicitly confirmed. When they answer some defaults (overturn
  3 and 6, say), ask about the rest before posting "other defaults confirmed" or removing
  `confirm-default`.
