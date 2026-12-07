---
name: ticket
description: How to work a GitHub issue ticket in an interactive session - read it, build it, tick its boxes, and finish with a Fixes line. Use when starting, building or finishing a ticket (an issue number or "queue 01"), or when told to tick or close one.
---

# Ticket

This skill is part of the work queue system and belongs to `tools/queue/`, not to porytools.
It lives in `.claude/skills/` only so Claude Code finds it. **If the queue is ever packaged as
a plugin, bundle this skill with it** (together with `/queue`).

Read `tools/queue/ticket-rules.md` and follow it. It is the single source for working a ticket
in any session, interactive or queued: everything done to a ticket goes
through `node tools/queue/queue.mjs` (`view`, `tick`, `comment`, `label`, `create`), never
`gh issue ...`.

For an interactive session in short:
1. `node tools/queue/queue.mjs view <n>`: read the ticket and its trusted comments.
2. Build it the way the project's instructions say.
3. Finish: `Fixes #<n>` on its own line in the last commit when every acceptance criterion is
   met; then `node tools/queue/queue.mjs tick <n>` (add `--except "<open box text>"` for any
   unmet one, and leave the `Fixes` line out).
