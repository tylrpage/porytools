# Parallel sessions

The owner sometimes runs several Claude Code sessions at once. Sessions sharing one folder
trip over each other: the stop hook type-checks the other session's half-done files, and
commits can sweep them in. So parallel work that edits files goes in a git worktree.

- **Deciding (before the first file edit of a task):** run `git status` and ListAgents.
  Use a worktree (EnterWorktree, or start with `claude -w <name>`) if another porytools
  session is busy (not idle), or if the tree has uncommitted changes this session didn't
  make. Otherwise work in the main folder on `main`. A queue run doesn't count: it has its
  own worktree and lands on `main` itself (`tools/queue/README.md`); while one is going
  (`node tools/queue/queue.mjs running` exits 0), steer clear of the area it works in. Idle peer sessions don't count. The
  owner's prompt overrides this either way. Read-only work (questions, planning) never needs
  a worktree.
- **In a worktree:** work on its own branch (git won't check out `main` twice) and commit
  checkpoints there, not on `main`. Run `npm install` and `npm run wasm` in `web/` first
  (`node_modules` and the WASM build aren't shared). If a dev server is needed, use the port
  Vite reports, since 5173 may be taken.
- **Shared files:** a worktree branch updates `ROADMAP.md` and `CLAUDE.md` itself, in the
  same commits as the work they describe. Leave lockfiles and `data/cards.json` to the
  main-folder session, or update them after merging, since they're generated and conflict
  badly.
- **Finishing:** tell the owner the branch is ready, then land it on `main` with no merge
  commit, so history stays linear: if `main` moved, rebase the branch onto it first, re-run
  the checks on the rebased branch, then fast-forward `main` from the main folder. If the
  rebase conflicts in `ROADMAP.md` or `CLAUDE.md`, resolve it by keeping both sides' edits,
  unless the two sides' rules contradict each other; on that, or any other conflict, stop
  and ask the owner. Then remove the worktree and branch, and if the branch changed Rust,
  run `npm run wasm` in the main folder's `web/` (the WASM build isn't committed, so the
  owner's dev server would otherwise run the old one). Never push from a worktree
  branch, because pushing `main` deploys.
- Hooks always run the main folder's copy of `.claude/hooks/` (`$CLAUDE_PROJECT_DIR`), even
  after EnterWorktree, so hook scripts must find the repo root with git from the session
  `cwd` or the edited file, never from their own location.
- Keep branches short-lived and split parallel tasks by area (e.g. Rust solver vs `web/`)
  so they rarely touch the same files.
