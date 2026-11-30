# porytools

A free, non-commercial suite of Pokémon TCG deck-analysis tools at **porytools.com**
(GitHub: `tylrpage/porytools`, public). Scope is tools that need **no strong TCG-playing
bot**.

**Mission:** help players review their own games. At any node of a replay (imported from
PTCG Live, later recorded), the replay view shows everything the player could have known:
the public board, what can be inferred (unseen cards, known deck top and bottom, the
opponent's known cards), and **analysis**: odds and a **line tree** toward a goal they
choose, from that node, within their turn. Later: their play vs. the best play, and the
opponent's odds of a combo from an assumed list. Setup odds from a decklist are the same
flow from node 0 of a new record; the odds page stays as the quick calculator. No free-play
"Explore" mode ([ADR 0003](docs/adr/0003-analysis-not-explore.md)).

Out of scope for now (needs strong bots; revisit later): matchup tables, practice opponents,
full win-probability game review.

Not in scope at all: showing meta information or other people's decklists. Users import
their own lists. Real tournament decklists (fetched from Limitless) are only an internal test
set; store just the decklists, not players, placements or meta shares.

Milestones and status live in `ROADMAP.md`. Keep it updated as work lands.

## Working with the owner
- Knows some TypeScript, is new to Rust.
- Plays the game. Treat them as the domain expert and the final reviewer for card effects.

## Dev workflow (Claude Code)
- Keep this file and `ROADMAP.md` current as work lands.
- Project hooks in `.claude/settings.json` (scripts in `.claude/hooks/`): Prettier formats
  each edited file under `web/` or `data/*.json`, rustfmt each `.rs` under `solver/`; at
  stop, if TypeScript in `web/` has uncommitted changes, `tsc -b` + `oxlint --deny-warnings`
  (incl. `jsx-a11y` accessibility rules) run, and if Rust in `solver/` does,
  `cargo clippy --all-targets -D warnings`. Failures block the stop to be fixed.
- Rust lives in `~/.cargo/bin`, which a shell may not have on its PATH yet: prefix
  `export PATH="$HOME/.cargo/bin:$PATH"` in Bash. After changing Rust types, run
  `cargo test` (regenerates `web/src/game/types/`, which is committed; CI checks it's
  current) and `npm run wasm` (rebuilds `web/src/game/wasm/`, not committed).
- Claude commits to `main` at coherent checkpoints (checks passing); the owner decides when
  to push, since pushing deploys the site.
- Run `/code-review` only after the owner accepts a milestone, not per change.
- Prefer a few project-specific skills/hooks over large generic config bundles.
- **Shared language:** `GLOSSARY.md` at the root defines porytools' terms. Use them in code,
  docs and UI text, and avoid the words listed under _Avoid_. Design work is settled with
  `/grill-me` (interview in rounds) or `/grill-with-docs` (the same, plus updating the
  glossary and `docs/adr/` as terms and decisions settle). Both are in `.claude/skills/`,
  adapted from mattpocock/skills (MIT).
- **Tickets and TDD:** the owner runs `/to-tickets` to cut a milestone into tracer-bullet
  tickets (one file each under `docs/tickets/<milestone>/`, status only in `ROADMAP.md`),
  each naming its test seams. Claude builds a ticket with the `tdd` skill: red → green at
  the agreed seams, expected values from card text, rulings and real logs, never from the
  code. Both adapted from mattpocock/skills (MIT).

## Parallel sessions
The owner sometimes runs several Claude Code sessions at once. Sessions sharing one folder
trip over each other: the stop hook type-checks the other session's half-done files, and
commits can sweep them in. So parallel work that edits files goes in a git worktree.
- **Deciding (before the first file edit of a task):** run `git status` and ListAgents.
  Use a worktree (EnterWorktree, or start with `claude -w <name>`) if another porytools
  session is busy (not idle), or if the tree has uncommitted changes this session didn't
  make. Otherwise work in the main folder on `main`. Idle peer sessions don't count. The
  owner's prompt overrides this either way. Read-only work (questions, planning) never needs
  a worktree.
- **In a worktree:** work on its own branch (git won't check out `main` twice) and commit
  checkpoints there, not on `main`. Run `npm install` and `npm run wasm` in `web/` first
  (`node_modules` and the WASM build aren't shared). If a dev server is needed, use the port Vite reports, since 5173 may be
  taken.
- **Shared files:** a worktree branch updates `ROADMAP.md` and `CLAUDE.md` itself, in the
  same commits as the work they describe. Leave lockfiles and `data/cards.json` to the
  main-folder session, or update them after merging, since they're generated and conflict
  badly.
- **Finishing:** tell the owner the branch is ready. Land it on `main` with no merge
  commit, so history stays linear: if `main` moved, rebase the branch onto it first, re-run
  the checks on the rebased branch, then fast-forward `main` from the main folder. If the
  rebase conflicts in `ROADMAP.md` or `CLAUDE.md`, resolve it by keeping both sides' edits,
  unless the two sides' rules contradict each other; on that, or any other conflict, stop
  and ask the owner. Then remove the worktree and branch. Never
  push from a worktree branch, because pushing `main` deploys.
- Hooks always run the main folder's copy of `.claude/hooks/` (`$CLAUDE_PROJECT_DIR`), even
  after EnterWorktree, so hook scripts must find the repo root with git from the session
  `cwd` or the edited file, never from their own location.
- Keep branches short-lived and split parallel tasks by area (e.g. Rust solver vs `web/`)
  so they rarely touch the same files.
- Before UI work, read `docs/ux-guidelines.md`. When the owner gives UX feedback that points
  at a pattern, fix it everywhere it applies and add a rule there.

## Constraints
- **Standard format only.** Legality comes from a configurable list of regulation marks,
  not hardcoded per card.
- Keep running costs near zero: static site, all compute client-side, no backend at first.
- Non-commercial fan site. Never host card images: card previews link to TCGdex's CDN
  (pokemontcg.io as fallback, never Scrydex): one URL per card in `cards.json`, plus a
  pokemontcg.io backup the site tries when TCGdex fails to load. Every page carries a
  "not affiliated with Nintendo / The Pokémon Company / Creatures / GAME FREAK" disclaimer.
- The name contains part of a Pokémon trademark (Porygon). Keep the site non-commercial and
  clearly disclaimed.

## Architecture
- **Hosting:** Cloudflare Pages (free), Cloudflare Web Analytics. Domain registered at
  Porkbun, with nameservers pointed to Cloudflare. Backend later only if needed (Workers +
  KV/D1 free tier).
- **Frontend:** TypeScript + Vite + React. Probability calculators (hypergeometric) in pure
  TS.
- **Solver core:** Rust → WASM (`wasm-bindgen` / `wasm-pack`), run in Web Workers (one per
  core). The same crate (`solver/`) builds natively for `cargo test` and batch precompute.
  `web/src/game/solver.ts` loads it; `npm run build` builds it first
  (`web/scripts/wasm/build-wasm.ts`, which installs Rust + wasm-pack on CI and Cloudflare
  Pages, whose image lacks them).
- **Testing:** CI runs tests over real tournament decklists (`data/test-decklists.json`,
  fetched from Limitless); later the native solver runs over them as a regression and
  performance suite. Nothing from them is published on the site.
- **Sharing:** decklist (and later game states) encoded in the URL (lz-string / base64 card
  IDs), no server.

## Game state & event log (shared format)
One format serves the solver, the opening analysis, and the future replay recorder/viewer:
- A **game record** is an initial state plus an ordered **event log** (draw, play card,
  attach, evolve, search → result, shuffle, prize taken, attack…). The state at any point
  is a fold over the events, which is what makes scrubbing a replay possible.
- Solver lines are emitted as event logs, so the replay viewer renders them.
  Analysis starts from any node in a record. Records always start from a new
  game (full history), never from a mid-game snapshot.
- States must represent **hidden information** explicitly: deck = known multiset with
  unknown order (or known order after a reveal), prizes = unknown / partially known,
  opponent hand = count only. The solver may only branch on what the player knows.
- Rust is the source of truth for the types (serde). TS types are generated from it, not
  hand-written twice. The format gets a version field from day one.
- The spec is `docs/game-format.md` (designed with the owner in M3). Live log import is
  `docs/live-import.md` (M3.5); records never hold guesses (`docs/adr/`). Records spell out every
  change, so folding needs card data but never card effects; legality is the engine's job.
- State is the table plus the history; everything else (once-per-turn, "KO last turn",
  Item lock…) is a Rust **query** over them, like Pichu's `CardQueries`. The spec's
  **state and query registry** lists every stored fact and query and which cards need it.
  When a card needs one that isn't listed, add the row with the code change.
- Turns are one global number internally (1 = first player's T1, 2 = second player's T1);
  the UI always shows the player's own count ("Your turn 2"), as the odds page does.
- Attacks are stored by position on the card and shown by name.

## Engine
Spec: `docs/engine.md` (designed with the owner, 2026-11-25/26).
- A full two-player rules engine, built in layers (setup → your turn → attacks, damage, KOs
  → Checkup and win/lose). Its purpose is to let the solver enumerate every legal line of a
  turn and price its chance steps; rules work follows what analysis of real turns needs.
  There is no second rules implementation.
- Official rules and rulings win; PTCG Live differences go in `docs/live-differences.md`.
- The engine never mutates state: commands become record actions with changes, applied by
  the fold. Commands come from generate-then-check, each rejection with a reason. Effects
  are a step queue of plain data that pauses at **choices** and **chance** (random or
  **called**, an internal word the UI never shows). A check ladder (KO → prizes → win/lose
  → promote) runs when the queue empties.
- No special goldfish mode. From a decklist alone the opponent is a **passive opponent**
  with a **placeholder Pokémon**; from a real record, analysis past your turn plays the
  opponent as passive on their real board. **Cheats** (after the solver) change the table
  outside the rules.
- Solver-specific caches live in the solver, never in the engine.

## Goals (solver targets)
Spec: `docs/solver.md`. A small, composable goal language rather than hardcoded checks.
All parts hold at the same moment, by the end of this turn (default) or a later turn against
a passive opponent; analysis uses only the turn player's knowledge (their projection).
In order of work:
- "At least N of a card name or group in hand".
- "At least N of a card name or group in play / Active / Bench" (top card only); a Stadium
  in play.
- "Pokémon X can attack with Y": Active, cost payable, nothing stops it, ignoring only the
  going-first turn 1 rule.
- "N Energy attached to Pokémon X".
- With the full rules: "Knock Out the opponent's X"; "opponent's hand at most N".
- `and` / `or` combinators, going first/second; later prizes, damage, multi-turn goals
  (never call those "sequences").

## Card data
- Source: PokemonTCG/pokemon-tcg-data JSON (backs pokemontcg.io), with TCGdex as an
  alternative and a local override file for new sets the source hasn't added yet.
- Fetched at **build time** only and filtered to Standard-legal into a compact `cards.json`.
- Needs a mapping from PTCG Live set codes (e.g. `TWM 128`) to data IDs (e.g. `sv6-128`).
  Collapse reprints with identical game text.
- The decklist parser accepts PTCG Live export and Limitless formats.

## Card effects (the hard part)
- Never parse card text with an LLM at runtime. Each card is one Rust file under
  `solver/src/cards/<set>/`: a declarative DSL (`card!`) that compiles to engine steps, any
  one-off hook, and its tests ([ADR 0002](docs/adr/0002-card-effects-as-rust.md)).
- Vanilla cards and text matching an approved template are generated from `cards.json`;
  the rest are written as drafts with tests. Errata and owner rulings become tests.
- Two statuses: **support** (supported / unsupported = treated as blank, per card kind in
  `docs/engine.md`) and **review** (verified / draft; drafts ship, marked "Not yet
  reviewed"). The owner reviews drafts in batches on the test board. The site reads them
  from `web/public/data/card-support.json`, which `cargo test` writes (committed, CI checks
  it): after `npm run cards`, run `cargo test`.
- Order of work: the meta ranking (card names ranked by play in the test decklists; only the
  order ships, never counts). The goal is every card supported.
- Write card files with the `card-file` skill (`.claude/skills/card-file/`): picking the
  next card, the DSL, adding a word or `Effect`, the per-card tests and the rulings card
  authors follow. Keep it current when the DSL or the testing helpers change.

## Solver correctness rules
- **No clairvoyance.** Sampling a shuffle and asking "does any line exist?" lets the search
  see deck order and prizes, which the player cannot, so it overestimates. Model draws as
  chance nodes and searches as decisions (expectimax). Prizes are unknown to the player.
  Deck order is unknown again after any shuffle.
- Practical reporting: lower bound (hint policy) + upper bound (clairvoyant) over the same
  sampled games, until expectimax gives the single optimal-play number.
- Search the engine's full commands (copies collapsed, order pruning); hints only order
  the search. No macro-move layer: it would silently miss lines.
- Performance: hands as multisets, transposition tables, dominance pruning, early exit.
- Rules to get right from day one: both players draw on their first turn; going first
  can't play a Supporter or attack on T1;
  mulligans; prizes are set aside after the opening hand; once-per-turn limits.
- Show the line tree alongside odds.
- Validate Monte Carlo against exact hypergeometric results on simple decks.
