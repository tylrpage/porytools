# porytools

A free, non-commercial suite of Pokémon TCG deck-analysis tools at **porytools.com**
(GitHub: `tylrpage/porytools`, public). Scope is tools that need **no strong TCG-playing
bot**.

**Mission:** help players review their own games. At any node of a replay (imported from
PTCG Live, later recorded), the replay view shows everything the player could have known
(public board, unseen cards, known deck top/bottom, the opponent's known cards) and
**analysis**: odds and a **line tree** toward a goal they choose, within their turn. Setup
odds from a decklist are the same flow from node 0 of a new record; the odds page stays as
the quick calculator. No free-play "Explore" mode ([ADR 0003](docs/adr/0003-analysis-not-explore.md)).

Out of scope for now (needs strong bots): matchup tables, practice opponents, full
win-probability game review. Never in scope: meta information or other people's decklists.
Real tournament decklists (from Limitless) are only an internal test set; store just the
decklists, not players, placements or meta shares.

Milestones and their plans live in `ROADMAP.md` (high level, no tickets); tickets are GitHub
issues. Update the roadmap when a milestone's status or plan changes, and this file as
work lands.

## Working with the owner
- Knows some TypeScript, is new to Rust. Plays the game: the domain expert and final
  reviewer for card effects.

## Model use
The main session can't change its own model; the owner switches it with `/model`.
- When the next task is routine (a card file from an approved template or close to an
  existing one, mechanical edits or renames, fixing lint/test failures, regenerating data,
  docs touch-ups), say in one line that Sonnet is enough and suggest `/model sonnet`.
- Opus stays for design and grilling, engine rules, line rules and draw groups, tricky debugging, and
  code review.
- Card files go to the `card-writer` agent (`.claude/agents/card-writer.md`, Sonnet) in
  batches. It skips cards that need a new DSL word, Effect, query or ruling and reports
  them back. The Opus session handles those itself, or asks the owner, then hands the
  card back.
- When spawning any other subagent, pass `model: "sonnet"` for searches, file sweeps and routine
  edits; leave it unset only for work that needs Opus judgment. Spawn subagents sparingly.

## Dev workflow
- Project hooks (`.claude/settings.json`, scripts in `.claude/hooks/`): Prettier on edited
  `web/` and `data/*.json` files, rustfmt on `solver/` `.rs` files. At stop, uncommitted TS
  in the session's checkout's `web/` runs `tsc -b` + `oxlint --deny-warnings` (incl.
  `jsx-a11y`); uncommitted Rust in `solver/` runs `cargo fmt --check` +
  `cargo clippy --all-targets -D warnings`. Failures block the stop.
- Rust is in `~/.cargo/bin`: prefix `export PATH="$HOME/.cargo/bin:$PATH"` in Bash. After
  changing Rust types, run `cargo test` from `solver/` (regenerates the committed
  `web/src/game/types/`; CI checks it; from the repo root with `--manifest-path` it misses
  `solver/.cargo/config.toml` and writes a stray `solver/bindings/`) and `npm run wasm` (rebuilds `web/src/game/wasm/`, not committed).
- Commit to `main` at coherent checkpoints (checks passing); the owner decides when to
  push, since pushing deploys.
- `/code-review` only after the owner accepts a milestone, not per change.
- **Shared language:** `GLOSSARY.md` defines porytools' terms. Use them in code, docs and
  UI text; avoid the words under _Avoid_. Design is settled with `/grill-me` or
  `/grill-with-docs` (which also updates the glossary and `docs/adr/`).
- **Tickets and TDD:** tickets are GitHub issues; the owner runs `/to-tickets` to write them
  (older ones are in git history). Build a ticket with the `tdd` skill: red → green at the
  agreed seams, expected values from card text, rulings and real logs, never from the code.
  Working a ticket in any session follows `tools/queue/ticket-rules.md` (the `ticket` skill):
  tickets only through `queue.mjs`, never `gh issue`; a built ticket ticks its acceptance checkboxes,
  and its last commit carries `Fixes #N` when every criterion is met. The roadmap doesn't
  list tickets.
- **Work queue** (`tools/queue/README.md`): the owner queues issues (`queued` label) and runs
  `node tools/queue/queue.mjs run`; each issue gets a fresh headless session that builds,
  commits `Fixes #N` in the queue worktree, and parks owner calls as `needs-owner`; the runner
  rebases the branch onto `main` and lands each built ticket (`queue.mjs land` retries).
  `/queue unblock` walks the owner through what's waiting. Unattended sessions follow `docs/queue-instructions.md`.
- **Analysis reports** (the JSON from "Report issue" or "Copy error"): the
  `analysis-report` skill. `web/scripts/repro/repro.ts` turns one into a job file and
  `solver/tests/report.rs` runs it and prints the line tree.
- Before UI work, read `docs/ux-guidelines.md`. UX feedback that points at a pattern: fix
  it everywhere and add a rule there.

## Parallel sessions
Before the first file edit of a task, run `git status` and ListAgents. If another porytools
session is busy, or the tree has changes this session didn't make, work in a git worktree;
otherwise on `main` in the main folder. The work queue doesn't count: it builds in its own
worktree (`../porytools-queue`, branch `queue`) and lands on `main` between tickets, so owner
sessions work on `main` as usual. While a run is going (`node tools/queue/queue.mjs running`
exits 0), avoid the area it is working in (the solver above all); that is a norm, not enforced.
Read-only work never needs a worktree. Worktree rules (setup, shared files, landing with no
merge commit, never pushing): `docs/parallel-sessions.md`.

## Constraints
- **Standard format only.** Legality from a configurable list of regulation marks.
- Near-zero running costs: static site, all compute client-side, no backend at first.
- Non-commercial fan site. Never host card images: previews link to TCGdex's CDN, with a
  pokemontcg.io fallback (never Scrydex), one URL per card in `cards.json`. Every page
  carries the "not affiliated with Nintendo / The Pokémon Company / Creatures / GAME FREAK"
  disclaimer. The name contains part of a trademark (Porygon), so stay clearly disclaimed.
- **License: AGPL-3.0-or-later** (MIT before December 2026). Every page's footer links the
  source (AGPL §13); contributions come in under `CONTRIBUTING.md`, which grants the owner
  relicensing rights. New dependencies must be AGPL-compatible (no GPL-2.0-only, no
  proprietary).

## Architecture
- Cloudflare Pages + Web Analytics; domain at Porkbun, DNS at Cloudflare. Backend only if
  needed (Workers + KV/D1 free tier).
- Frontend: TypeScript + Vite + React; hypergeometric calculators in pure TS.
- Solver core: Rust → WASM (`solver/`, wasm-pack) in Web Workers; the same crate builds
  natively for `cargo test` and batch precompute. `web/src/game/solver.ts` loads it;
  `npm run build` builds it first (`web/scripts/wasm/build-wasm.ts`, which installs Rust +
  wasm-pack on CI and Cloudflare Pages).
- Tests run over real tournament decklists (`data/test-decklists.json`); nothing from them
  is published.
- Sharing: decklists encoded in the URL (lz-string), no server. Records and Studies
  (record + questions + notes) are copy-and-paste codes; short share links come later with
  a backend.

## Specs (read the relevant one before working in its area)
- `docs/game-format.md`: game record = initial state + event log, folded; hidden
  information; the **state and query registry** (when a card needs an unlisted fact or
  query, add the row with the code change). Rust types are the source of truth; TS is
  generated. `docs/live-import.md`: PTCG Live import; records never hold guesses.
- `docs/rulings.md`: owner rulings, and the rulebook and compendium to check before asking
  the owner a ruling.
- `docs/engine.md`: the one rules engine (generate-then-check commands, step queue with
  choices and chance, check ladder, passive opponent, cheats). Official rules win; PTCG
  Live differences go in `docs/live-differences.md`.
- `docs/solver.md`: goals language and solver correctness. Non-negotiable: **no
  clairvoyance** (draws are chance nodes, searches are decisions, prizes unknown, order
  unknown after a shuffle). **Line rules** propose the lines and **draw groups** value the
  chance steps ([ADR 0004](docs/adr/0004-line-rules-not-exhaustive-search.md)): a line's
  odds are exact and never over-claimed; a line no rule proposes is a **missed line**, fixed
  by a new rule. Outs are ways with requirements ([ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md)):
  spent outs stop tracking cards, covered requirements change only the lines proposed. Goal parts
  only declare pieces; line rules belong to pieces, never to goal parts, and are written once
  ([ADR 0008](docs/adr/0008-goal-parts-declare-pieces.md), decided, being built). The M6 expectimax is only the tests' reference: never run automatically
  when it takes over a minute; a bigger run needs the owner's OK and a time estimate.
  **The pillars** ([ADR 0009](docs/adr/0009-solver-pillars.md); owner, critical): all solver
  work follows them strictly. Read them before any solver change: one map, a way is anything
  that makes a piece true, a card judged by what its effect does on this board (the map
  proposes, the engine decides), rules written once per kind of fact, card knowledge only in
  card files, propose freely and value exactly, a special case needs the owner's OK. A solver
  change says how each new condition is decided (its "read from" line).
  **The map of ways** (M6c, decided, being built; [ADR 0010](docs/adr/0010-the-map-of-ways.md),
  `docs/solver.md`, "The map of ways"): one graph of pieces and ways per analysis question
  replaces the line rules' separate readers, and the answer becomes a range from a floor to a
  ceiling ([ADR 0011](docs/adr/0011-the-odds-are-a-range.md)), never sampled.
- Turns are one global number internally; the UI always shows the player's own count.

## Cards
- Data: PokemonTCG/pokemon-tcg-data (TCGdex alternative, local override file), fetched at
  build time into a compact Standard-only `cards.json`; Live set codes map to data IDs;
  reprints with identical text collapse. The decklist parser takes Live and Limitless.
- Effects: never parse card text with an LLM at runtime. One Rust file per card under
  `solver/src/cards/<set>/` in the `card!` DSL ([ADR 0002](docs/adr/0002-card-effects-as-rust.md)).
  Write them with the `card-file` skill, and keep it current when the DSL or test helpers
  change. Statuses (support, review; support is relative to the analyses offered, [ADR 0006](docs/adr/0006-support-relative-to-offered-analyses.md)) reach the site via `web/public/data/card-support.json`,
  written by `cargo test`: after `npm run cards`, run `cargo test`.
- The owner reviews draft cards in batches from `npm run review-sheet` (a local
  `review-sheet.html`: printed text, card file, tests). After a card file changes, run
  `cargo test --test solver_speed_ups stale -- --ignored --nocapture` and tell the owner
  which wide-run games went stale; rerun them only when the owner says.
