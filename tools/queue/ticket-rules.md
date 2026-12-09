# Ticket rules

How any session, interactive or queued, works a ticket. Tickets are GitHub issues. Nothing
here is project-specific; the project's own instructions say how to build and check.

## Tickets go through `queue.mjs`

Everything done to a ticket (an issue, its labels and comments) is
`node tools/queue/queue.mjs <command>`: never `gh issue ...` directly, never a token. One path
means one place that marks automated posts, filters untrusted comments (the repo is public)
and decides who acts as whom. Other GitHub work (pull requests, CI, repo settings) is outside
these rules; `gh` is fine there, in interactive sessions.

| Need | Command |
|---|---|
| Read a ticket and its trusted comments | `view <n>` |
| Tick the acceptance boxes you met | `tick <n> [--except <text>]...` |
| Post a note | `comment <n> <file\|->` |
| Change labels / requeue | `label <n> --add X --remove Y`, `requeue <n>` |
| Open a ticket | `create --title T --file body.md [--milestone M] [--label L]...` |
| Rewrite a ticket's body (an idea into a ticket) | `edit <n> --file body.md [--title T]` |
| Close an idea that tickets now cover, or that is dropped | `close <n> [--not-planned]` |

**Queued sessions don't call any of these.** The runner has no token for them by design: it
reads the ticket for them, and after they report `built` it ticks the boxes, posts the result
and sets the labels.

## Working a ticket

- One ticket at a time. A `**Blocked by:** #N` line means the blocker is closed, or built and
  waiting for a push, before you start.
- Build it the way the project instructions say; the ticket's seams and acceptance criteria
  are the definition of done. Commit at coherent checkpoints, never push.
- Tickets are not listed in roadmaps or planning docs.

## Finishing

- **All acceptance criteria met:** the last commit's message ends with `Fixes #N` on its own
  line, so the owner's push closes the ticket. Tick every box (queued: the runner does it).
- **Any criterion not met** (including ones that wait on the owner, such as "owner accepts
  after a few real runs"): leave `Fixes #N` out, tick only the boxes you met
  (`tick <n> --except "<text of the open box>"`), and say which stayed open and why.
- Never close a ticket yourself: the push of its `Fixes #N` commit does.
- An **idea** (the `idea` label) is different: it is resolved once it has become work, not
  when that work is built. When tickets now cover an idea, consider closing it (`close <n>`)
  with a comment naming them. An idea rewritten into a ticket itself stays open until built,
  like any ticket.
