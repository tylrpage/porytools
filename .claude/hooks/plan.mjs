// Decides which Stop-hook checks run, from the checkout's uncommitted files. Every session
// works in its own checkout (the main folder, a worktree, or the queue's worktree), so the
// uncommitted files there are that session's, however they were changed (Edit, Write or Bash).
import { execFileSync } from "node:child_process";

// -uall lists each file in a new folder (plain status folds it into "?? web/src/odds/"), and
// -z with quotePath off prints paths raw, so non-ASCII names aren't quoted.
const changedIn = (root, dir, pattern) =>
  execFileSync("git", ["-c", "core.quotePath=false", "status", "--porcelain", "-uall", "-z", "--", dir], {
    cwd: root,
    encoding: "utf8",
  })
    .split("\0")
    .some((entry) => pattern.test(entry));

// Which checks run at stop: { web, solver } booleans. A check runs when its area has an
// uncommitted file of its kind in `root`.
export function plannedChecks({ root }) {
  return {
    web: changedIn(root, "web", /\.(ts|tsx|mts|cts)$/),
    solver: changedIn(root, "solver", /(\.rs|Cargo\.toml|rustfmt\.toml)$/),
  };
}
