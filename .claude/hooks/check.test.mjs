// Run: node --test .claude/hooks/check.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { plannedChecks } from "./plan.mjs";

const git = (args, cwd) => execFileSync("git", args, { cwd, encoding: "utf8" });

function repo() {
  const root = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "hook-check-")), "repo");
  fs.mkdirSync(path.join(root, "solver", "src"), { recursive: true });
  fs.mkdirSync(path.join(root, "web", "src"), { recursive: true });
  git(["init", "-b", "main"], root);
  git(["config", "user.email", "t@example.com"], root);
  git(["config", "user.name", "t"], root);
  for (const f of ["solver/src/lib.rs", "web/src/a.ts", "README.md"]) fs.writeFileSync(path.join(root, f), "x\n");
  git(["add", "."], root);
  git(["commit", "-m", "one"], root);
  return root;
}

// Change a file and leave it uncommitted, however a session might (Edit, Write or Bash).
const edit = (root, rel) => fs.writeFileSync(path.join(root, rel), `${Math.random()}\n`);

test("a clean checkout runs nothing", () => {
  assert.deepEqual(plannedChecks({ root: repo() }), { web: false, solver: false });
});

test("uncommitted Rust gets the solver checks", () => {
  const root = repo();
  edit(root, "solver/src/lib.rs");
  assert.deepEqual(plannedChecks({ root }), { web: false, solver: true });
});

test("uncommitted TS gets tsc and oxlint", () => {
  const root = repo();
  edit(root, "web/src/a.ts");
  assert.deepEqual(plannedChecks({ root }), { web: true, solver: false });
});

test("a new file in a new folder counts", () => {
  const root = repo();
  fs.mkdirSync(path.join(root, "solver", "src", "cards"));
  edit(root, "solver/src/cards/new.rs");
  assert.deepEqual(plannedChecks({ root }), { web: false, solver: true });
});

test("a committed change no longer triggers its check", () => {
  const root = repo();
  edit(root, "solver/src/lib.rs");
  edit(root, "web/src/a.ts");
  git(["commit", "-am", "two"], root);
  assert.deepEqual(plannedChecks({ root }), { web: false, solver: false });
});

test("other files and another checkout's changes trigger nothing", () => {
  const root = repo();
  edit(root, "README.md");
  edit(repo(), "solver/src/lib.rs");
  assert.deepEqual(plannedChecks({ root }), { web: false, solver: false });
});
