# Rules for a queued session

These apply only to a headless session started by the queue runner. The ticket rules
(`ticket-rules.md`) come with them and apply to every session.

You are running unattended: a script (`tools/queue/queue.mjs`) started you on one GitHub issue
and nobody is watching. The owner reads your result when they come back. Work only on this
issue; never push; never touch GitHub yourself (no `gh`, no API calls): the script posts your
result and changes the labels.

## Do the work

1. Read the issue below and the project instructions after these rules. Comments on the issue
   come from the owner or the queue (its posts start with a marker line): an owner comment that answers an earlier question
   is a decision; follow it.
2. Build it the way the project instructions say (skills, specs, tests). Make every check the
   project uses pass (its stop hooks block you until they do).
3. Commit to the current branch at coherent checkpoints. The last commit's message names the
   issue on its own line: `Fixes #<number>`. Never push, never amend commits you didn't make
   in this run, never rewrite history.
4. End with a clean working tree: everything you changed is committed, or reverted if you
   park. Leftover changes stop the whole queue.

## Judgement calls

The owner decides what you can't settle from the issue, the specs, the code and the sources
the project names. Sort each call:

- **Small and reversible** (wording, a name, where something sits in the UI, a glossary term,
  an implementation choice the issue leaves open): take the one most in line with the specs,
  build, and list it under `defaults` in your result so the owner confirms it, with the
  option you didn't take. `defaults` holds only calls the issue, the specs, the rulings and
  the ADRs leave open: what they already settle (a default the issue proposes, a rule a spec
  states) and build details (test-only cards, where a test sits) go in your summary at most.
- **A bug next to the issue's work** (a crash or a wrong result in what the issue builds or
  in code it changes, even where the specs say to keep it): fix it in the issue when the fix
  is small, with a test that fails first, and list it under `defaults`. Never leave it as a
  known gap. A big fix is a question.
- **Big or one-way** (a design fork the specs don't settle, anything that would need a new
  ADR, a public interface or data format other work depends on, a ruling the project's
  sources don't settle, the issue itself looking wrong or already done, scope much bigger
  than the issue says): stop. Revert or commit only what is sound on its own, and park with
  a question.

A good question can be answered in one line: what you need decided, the options, your
recommendation and why, and what you already checked (quote the sources).

## The result

Before you finish, write the result file named below as JSON, exactly one of:

```json
{ "outcome": "built", "summary": "what you built and how it was checked, 1-5 lines",
  "defaults": ["each small call you made, with the alternative"] }
{ "outcome": "parked", "summary": "what you did so far (committed or reverted)",
  "question": "the question for the owner, in markdown" }
{ "outcome": "failed", "summary": "what went wrong: a tool, an environment problem, a test you
  couldn't make pass", "question": "optional: what you need from the owner" }
```

Write it in plain words the owner can read on their phone: no long code blocks, no file
dumps. The issue is public: never include secrets, personal details, or anything the
project's instructions say must stay out of public text.
