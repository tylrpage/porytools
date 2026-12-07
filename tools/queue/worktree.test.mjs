// Run: node --test tools/queue/
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { ensureWorktree, git, headOf, isClean } from './worktree.mjs'

function repo() {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'queue-wt-'))
  const root = path.join(base, 'main')
  fs.mkdirSync(root)
  git(['init', '-b', 'main'], root)
  git(['config', 'user.email', 't@example.com'], root)
  git(['config', 'user.name', 't'], root)
  fs.writeFileSync(path.join(root, 'a.txt'), 'a\n')
  git(['add', '.'], root)
  git(['commit', '-m', 'one'], root)
  return { base, root, dir: path.join(base, 'queue-wt') }
}

test('creates the worktree on a new branch from base', () => {
  const { root, dir } = repo()
  const r = ensureWorktree({ root, dir, branch: 'queue', base: 'main' })
  assert.equal(r.created, true)
  assert.equal(git(['branch', '--show-current'], dir).trim(), 'queue')
  assert.equal(headOf(dir), headOf(root))
})

test('creating twice is a no-op', () => {
  const { root, dir } = repo()
  ensureWorktree({ root, dir, branch: 'queue', base: 'main' })
  const before = git(['worktree', 'list', '--porcelain'], root)
  const r = ensureWorktree({ root, dir, branch: 'queue', base: 'main' })
  assert.equal(r.created, false)
  assert.equal(git(['worktree', 'list', '--porcelain'], root), before)
})

test('reuses an existing branch whose worktree was removed', () => {
  const { root, dir } = repo()
  ensureWorktree({ root, dir, branch: 'queue', base: 'main' })
  git(['worktree', 'remove', dir], root)
  assert.equal(ensureWorktree({ root, dir, branch: 'queue', base: 'main' }).created, true)
})

test('refuses a path that holds another branch', () => {
  const { root, dir } = repo()
  git(['worktree', 'add', '-b', 'other', dir], root)
  assert.throws(() => ensureWorktree({ root, dir, branch: 'queue', base: 'main' }), /not "queue"/)
})

test('refuses a folder that is not a worktree of the repo', () => {
  const { root, dir } = repo()
  fs.mkdirSync(dir)
  assert.throws(
    () => ensureWorktree({ root, dir, branch: 'queue', base: 'main' }),
    /not a worktree/,
  )
})

test('the clean check looks at the worktree, not the main folder', () => {
  const { root, dir } = repo()
  ensureWorktree({ root, dir, branch: 'queue', base: 'main' })
  fs.writeFileSync(path.join(root, 'a.txt'), 'dirty\n')
  assert.equal(isClean(root), false)
  assert.equal(isClean(dir), true)
  fs.writeFileSync(path.join(dir, 'b.txt'), 'x\n')
  assert.equal(isClean(dir), false)
})
