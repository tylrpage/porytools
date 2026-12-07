// Shared by format.mjs (records) and check.mjs (decides). Each session's own Write/Edit
// paths are kept in a small file outside the repo, so the Stop hook checks only areas this
// session edited, not another session's half-done files in the same folder.
// Known gap, accepted: files changed only through Bash (sed, scripts) aren't recorded.
import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";

const defaultDir = () => path.join(os.tmpdir(), "porytools-hooks");

const recordFile = (sessionId, dir) => path.join(dir, `${String(sessionId).replace(/[^\w.-]/g, "_")}.txt`);

export function recordEdit(sessionId, absPath, dir = defaultDir()) {
  if (!sessionId) return;
  mkdirSync(dir, { recursive: true });
  appendFileSync(recordFile(sessionId, dir), `${absPath}\n`);
}

const isUncommitted = (root, rel) =>
  execFileSync("git", ["status", "--porcelain", "-z", "--", rel], { cwd: root, encoding: "utf8" }).length > 0;

// Which checks run at stop: { web, solver } booleans. A check runs when a file this session
// recorded is in its area and is still uncommitted in `root`. No session id or record: none.
export function plannedChecks({ root, sessionId, dir = defaultDir() }) {
  const none = { web: false, solver: false };
  if (!sessionId) return none;
  const file = recordFile(sessionId, dir);
  if (!existsSync(file)) return none;
  const result = { ...none };
  const paths = new Set(readFileSync(file, "utf8").split("\n").filter(Boolean));
  for (const abs of paths) {
    const rel = path.relative(root, abs);
    if (rel.startsWith("..") || path.isAbsolute(rel)) continue;
    const top = rel.split(path.sep)[0];
    const isWeb = top === "web" && /\.(ts|tsx|mts|cts)$/.test(rel);
    const isSolver = top === "solver" && (rel.endsWith(".rs") || path.basename(rel) === "Cargo.toml");
    if (!(isWeb && !result.web) && !(isSolver && !result.solver)) continue;
    if (!isUncommitted(root, rel)) continue;
    if (isWeb) result.web = true;
    if (isSolver) result.solver = true;
  }
  return result;
}
