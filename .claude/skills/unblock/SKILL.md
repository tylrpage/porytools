---
name: unblock
description: Walk the owner through the work queue's parked issues (needs-owner) and defaults to confirm (confirm-default), one at a time; post each decision as the bot and requeue. Use when the owner says /unblock or asks what's waiting on them.
disable-model-invocation: true
---

# Unblock

The owner's half of the work queue (`tools/queue/README.md`). They answer here in chat; the
public issue gets only a short decision note, posted by the bot.

## 1. What's waiting

Run `node tools/queue/queue.mjs status`. If nothing needs the owner, say so and stop.

## 2. One issue at a time

Needs-owner issues first, then confirm-default. For each:

1. Read it: `gh issue view <n> --repo <repo> --comments` (the last bot comment holds the
   question or the defaults). Read the code or specs it points at only as far as you need to
   give a recommendation.
2. Put it to the owner in the `grilling` round format: the question in one or two lines,
   the options, your recommendation and why. For rulings, quote what `docs/rulings.md`, the
   rulebook and the compendium say. For a failure, say what failed and whether to retry,
   fix the ticket, or drop it.
3. When the owner answers, write the decision note: one to three lines, the decision and
   anything the next session must know. Only the decision: not the owner's reasoning in
   their words, not side remarks, nothing they'd rather keep out of a public record. Post it
   and set the labels:
   - parked, answered: `comment <n> -` (note on stdin), then `requeue <n>`
   - default confirmed: `label <n> --remove confirm-default`
   - default overturned: post the note, `label <n> --remove confirm-default`, and either
     fix it now (small) or open a follow-up issue the owner queues
   - ticket wrong: edit the issue body with the owner, then requeue
4. A new owner ruling also gets a row in `docs/rulings.md`; a design decision goes where
   the project keeps them (glossary, ADR, spec), committed.

All `queue.mjs` commands are `node tools/queue/queue.mjs ...`; they post as the bot.

## 3. Wrap up

Show `status` again and offer to queue more issues. Remind the owner to start the run in
their own terminal (`node tools/queue/queue.mjs run`), so it outlives this session.
