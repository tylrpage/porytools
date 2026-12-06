---
name: queue
description: Drive the work queue from a Claude session - /queue status, /queue run [N], /queue stop, /queue queue <issues>, /queue log. Thin wrapper over tools/queue/queue.mjs.
disable-model-invocation: true
---

# Queue

The owner's commands for the work queue (`tools/queue/README.md`), so they never need a
separate terminal. Every action is a `node tools/queue/queue.mjs ...` call from the repo
root; don't do by hand what a command does.

| Owner types | Do |
|---|---|
| `/queue` or `/queue status` | Run `status`; show its output as is, then one line on what to do next (e.g. "2 need you: `/unblock`"). |
| `/queue run` or `/queue run N` | Start the runner in **its own PowerShell window**, so it outlives this session: `Start-Process powershell -WorkingDirectory (git rev-parse --show-toplevel) -ArgumentList '-NoExit','-Command','node tools/queue/queue.mjs run'` (append ` --max N` inside the command when given). First run `run --dry-run` and tell the owner which issue goes first; refuse if the tree is dirty. |
| `/queue stop` | Create `.queue/STOP`: the runner stops after the current issue. |
| `/queue queue 5 6 7` (add `sonnet` to run them on Sonnet) | `label <n> --add queued` for each (plus `--add sonnet`), then `status`. |
| `/queue log` | Show the last lines of the newest file in `.queue/logs/`, and the last entries of `.queue/history.jsonl`. |

While a run is going, don't edit files in this repo from this session: the runner works on the
same branch and folder.
