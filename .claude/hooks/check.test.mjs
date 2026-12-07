// Run: node --test .claude/hooks/check.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { plannedChecks, recordEdit } from "./plan.mjs";

const git = (args, cwd) => execFileSync("git", args, { cwd, encoding: "utf8" });

function repo() {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), "hook-check-"));
  const root = path.join(base, "repo");
  fs.mkdirSync(path.join(root, "solver", "src"), { recursive: true });
  fs.mkdirSync(path.join(root, "web", "src"), { recursive: true });
  git(["init", "-b", "main"], root);
  git(["config", "user.email", "t@example.com"], root);
  git(["config", "user.name", "t"], root);
  for (const f of ["solver/src/lib.rs", "web/src/a.ts", "README.md"]) fs.writeFileSync(path.join(root, f), "x\n");
  git(["add", "."], root);
  git(["commit", "-m", "one"], root);
  return { root, dir: path.join(base, "records") };
}

// Edit a file (uncommitted) and record it for a session, as format.mjs does.
function edit({ root, dir }, session, rel) {
  const abs = path.join(root, rel);
  fs.writeFileSync(abs, `${Math.random()}\n`);
  recordEdit(session, abs, dir);
}

test("only the session that edited Rust gets clippy", () => {
  const r = repo();
  edit(r, "A", "solver/src/lib.rs");
  edit(r, "B", "README.md");
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "A", dir: r.dir }), { web: false, solver: true });
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "B", dir: r.dir }), { web: false, solver: false });
});

test("only the session that edited TS gets tsc and oxlint", () => {
  const r = repo();
  edit(r, "A", "web/src/a.ts");
  edit(r, "B", "solver/src/lib.rs");
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "A", dir: r.dir }), { web: true, solver: false });
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "B", dir: r.dir }), { web: false, solver: true });
});

test("a recorded file that was committed no longer triggers its check", () => {
  const r = repo();
  edit(r, "A", "solver/src/lib.rs");
  edit(r, "A", "web/src/a.ts");
  git(["commit", "-am", "two"], r.root);
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "A", dir: r.dir }), { web: false, solver: false });
});

test("a missing session id or record runs nothing", () => {
  const r = repo();
  edit(r, "A", "solver/src/lib.rs");
  const none = { web: false, solver: false };
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: undefined, dir: r.dir }), none);
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "nobody", dir: r.dir }), none);
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "A", dir: path.join(r.dir, "missing") }), none);
});

test("edits outside the checkout don't trigger checks", () => {
  const r = repo();
  const other = repo();
  edit(other, "A", "solver/src/lib.rs");
  recordEdit("A", path.join(other.root, "solver/src/lib.rs"), r.dir);
  assert.deepEqual(plannedChecks({ root: r.root, sessionId: "A", dir: r.dir }), { web: false, solver: false });
});
