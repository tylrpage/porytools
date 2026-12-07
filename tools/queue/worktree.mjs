// Git helpers for the queue's dedicated worktree. Pure functions of paths: no config, no
// GitHub, so `worktree.test.mjs` can run them against throwaway repos.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

export function git(args, cwd) {
  return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
}

const samePath = (a, b) => path.resolve(a).toLowerCase() === path.resolve(b).toLowerCase()

const branchExists = (root, branch) => {
  try {
    git(['rev-parse', '--verify', '--quiet', `refs/heads/${branch}`], root)
    return true
  } catch {
    return false
  }
}

// Creates the worktree at `dir` on `branch` (branching from `base` when the branch is new).
// Running it again is a no-op. Throws if `dir` already holds something else.
export function ensureWorktree({ root, dir, branch, base }) {
  if (fs.existsSync(dir)) {
    const registered = git(['worktree', 'list', '--porcelain'], root)
      .split('\n')
      .some((l) => l.startsWith('worktree ') && samePath(l.slice('worktree '.length), dir))
    if (!registered) throw new Error(`${dir} exists and is not a worktree of this repo.`)
    const current = git(['branch', '--show-current'], dir).trim()
    if (current !== branch) {
      throw new Error(`${dir} is a worktree on "${current || 'a detached HEAD'}", not "${branch}".`)
    }
    return { created: false }
  }
  if (branchExists(root, branch)) git(['worktree', 'add', dir, branch], root)
  else git(['worktree', 'add', '-b', branch, dir, base], root)
  return { created: true }
}

export const isClean = (cwd) => git(['status', '--porcelain'], cwd).trim() === ''
export const headOf = (cwd) => git(['rev-parse', 'HEAD'], cwd).trim()
