// Keeping the queue branch in step with main, and landing finished tickets on it. Pure
// functions of paths ({ root, dir, branch, base }), tested against throwaway repos in
// `land.test.mjs`. History stays linear: rebase, then fast-forward, never a merge commit.
import { git } from './worktree.mjs'

const failure = (e) => String(e.stderr || e.message).trim()

// Rebases the queue branch onto main. A conflict is aborted, which leaves the worktree clean
// at its previous tip; with `keepConflict` it is left for the owner to resolve instead.
export function rebaseOntoMain({ dir, base }, { keepConflict = false } = {}) {
  try {
    git(['rebase', base], dir)
    return { ok: true }
  } catch (e) {
    if (!keepConflict) git(['rebase', '--abort'], dir)
    return { ok: false, detail: failure(e) }
  }
}

// Rebases the whole stack onto main, then fast-forwards main to it from the main folder.
// Returns { landed: true } or { landed: false, reason, detail }, reason being "conflict",
// "main-folder-branch" or "overlap". Nothing is ever lost: every failure leaves both folders
// as they were.
export function land(o, opts = {}) {
  const { root, branch, base } = o
  const current = git(['branch', '--show-current'], root).trim()
  if (current !== base) {
    return {
      landed: false,
      reason: 'main-folder-branch',
      detail: `the main folder is on "${current || 'a detached HEAD'}", not ${base}`,
    }
  }
  const rebased = rebaseOntoMain(o, opts)
  if (!rebased.ok) return { landed: false, reason: 'conflict', detail: rebased.detail }
  try {
    git(['merge', '--ff-only', branch], root)
  } catch (e) {
    const detail = failure(e)
    if (/overwritten|untracked working tree files/.test(detail)) {
      return { landed: false, reason: 'overlap', detail }
    }
    throw e
  }
  return { landed: true }
}

// Commits on the queue branch that aren't on main, oldest first, each mapped to its issue by
// the "Fixes #N" line (null when it has none).
export function notLanded({ root, branch, base }) {
  const out = git(['log', '--reverse', '--format=%H%x1f%s%x1f%b%x1e', `${base}..${branch}`], root)
  return out
    .split('\x1e')
    .map((r) => r.trim())
    .filter(Boolean)
    .map((r) => {
      const [hash, subject, body = ''] = r.split('\x1f')
      const m = body.match(/\bFixes #(\d+)/i)
      return { hash, subject, issue: m ? Number(m[1]) : null }
    })
}

export const REASONS = {
  conflict: 'the rebase onto main conflicted (aborted; the queue worktree is clean)',
  'main-folder-branch': 'the main folder is on another branch',
  overlap: "the main folder's uncommitted edits overlap the incoming files",
}
