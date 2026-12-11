# porytools roadmap

High-level planning: the milestones, what each delivers, and where it stands. No deadlines;
ordered by dependency. Each milestone ends with something shippable on porytools.com.
Status: ☐ todo · ◐ in progress · ☑ done.

Tickets are GitHub issues, grouped by milestone (`<milestone> <NN>: <title>`); ideas carry
the `idea` label. This file changes when a milestone's status or plan does, not per ticket.
Finished tickets' notes are in git history (the roadmap and `docs/tickets/` before 2026-12-07).

Issues: [all open](https://github.com/tylrpage/porytools/issues) ·
[ideas](https://github.com/tylrpage/porytools/issues?q=is%3Aopen+label%3Aidea)

---

## M0 — Foundations ☑
Repo, toolchain, CI, and the site live on Cloudflare Pages (every push to `main` deploys),
with the shell: header, nav, footer disclaimer, About, 404.

## M1 — Card data & decklist import ☑
`npm run cards` builds the compact Standard-only `cards.json` (pokemon-tcg-data, TCGdex for
missing sets, `data/overrides.json`), print IDs as PTCG Live writes them, reprints
collapsed, one image URL per card (never hosted). The decklist parser (Live and Limitless),
the deck view (`/deck`), decklists in the URL and in localStorage, and the real-decklist
test set (`data/test-decklists.json`, internal only).

## M2 — Probability calculators (first public release) ☑
Exact odds in pure TS (`web/src/odds/`): mulligans, opening hand given no mulligan, prizes,
seen by your turn N, card groups. One engine deals hand, prizes and draws together, tested
against brute force, closed forms and Monte Carlo. UX rules in `docs/ux-guidelines.md`.

## M3 — Game state & event-log format ☑
The game record (`docs/game-format.md`): initial state plus an event log, folded; viewpoints;
a tree of nodes for branches; the state and query registry. Rust types with generated TS,
the Rust crate built native and WASM, and the visual replay viewer (`docs/replay-viewer.md`).

## M3.5 — PTCG Live log import ☑
Paste a Live log and your decklist, settle what the log doesn't prove, watch the game.
Spec: `docs/live-import.md`; no guesses in records: `docs/adr/0001-no-guesses-in-records.md`.
The Rust importer (inference, questions, clues, the prize question) and the `/replay`
import flow, over the owner's Live logs (`solver/tests/fixtures/live/`).

## Engine & solver plan
Designed with the owner (grill, 2026-11-25/26): `docs/engine.md` (engine, card files,
support/review, cheats, passive opponent), `docs/solver.md` (goals, odds range, expectimax,
search), card effects as Rust: `docs/adr/0002-card-effects-as-rust.md`, Live vs official
rules: `docs/live-differences.md`. Replaces the old M4 (goldfish simulator), M5 (meta deck
coverage) and M6 (proper solver).
Re-aimed with the owner (grill, 2026-11-30): analysis in the replay view, not Explore
(`docs/adr/0003-analysis-not-explore.md`). The engine exists so the solver can enumerate
every legal line of a turn and price its chance steps.
Re-aimed again (grill, 2026-12-03): the solver follows line rules and values chance steps by
draw groups (`docs/adr/0004-line-rules-not-exhaustive-search.md`); the engine plays and checks
every step of the lines they propose.

## M4 — Engine core ☑
The one rules engine (`docs/engine.md`): commands, the step queue with choices and chance,
the check ladder, the passive opponent; setup through attacks, evolving, retreating,
Abilities, triggers, Weakness and Resistance, Special Conditions and Checkup; the `card!` DSL
(ADR 0002), generated vanilla and template cards, support and review status on the site,
and the `card-file` skill. Cross-checked against PTCG Live and the rulebook.

## M5 — Replay knowledge ☑
Direction (owner, 2026-11-30, `docs/adr/0003-analysis-not-explore.md`): the replay view
shows everything the player could have known at a node, inferred without the solver
(`docs/replay-viewer.md`, "Knowledge"): prizes face down until your first deck search, your
deck and prize lists, the opponent's deck list, the "Both players" viewpoint, known deck
tops and bottoms. Reviewed with M6a (owner, 2026-12-07).

## M6 — Solver: Odds from here ☑
Spec: `docs/solver.md`. Odds toward a goal from any node, shown in the replay view's
Analysis tab. Closed (owner grill, 2026-12-03): the exhaustive expectimax never finished
real turns, so the solver moved to line rules and draw groups in M6a (ADR 0004). What's
built stays as the tests' reference.

## M6a — Solver: line rules and draw groups ☑
Spec: `docs/solver.md`, "Line rules and draw groups" and "The line tree";
[ADR 0004](docs/adr/0004-line-rules-not-exhaustive-search.md),
[ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md),
[ADR 0007](docs/adr/0007-refused-line-skipped.md). Line rules propose the lines, the engine
checks every step, draw groups value each chance step by the closed form. A line's odds are
exact and never over-claimed; a line no rule proposes is a missed line, found by feedback
and the tests. In hand goals, this turn. Reviewed and accepted by the owner (M6a 10, with M5,
2026-12-07); its code review and the wide run's reruns wait for M6b's. [Tickets](https://github.com/tylrpage/porytools/issues?q=milestone%3AM6a)

## M6b — Can attack goal ☐
Spec: `docs/solver.md`, "Can attack goal (M6b)"; `docs/engine.md`, "Continuous effects,
Provides, restrictions, lockouts (M6b)"; [ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md)
(extended), [ADR 0006](docs/adr/0006-support-relative-to-offered-analyses.md). Tickets
01–07 (engine and DSL) go before the M6a review; 08–12 build on M6a's line rules and wait for
it (owner, 2026-12-05). Takes from M8 the cost and provision halves of continuous effects and
Special Energy; damage, HP, Weakness, prevention and prize kinds are declared from here and
applied in M8. [Tickets](https://github.com/tylrpage/porytools/issues?q=milestone%3AM6b)

Before its review, the two sets of line rules (In hand's and the pieces') become one model
([ADR 0008](docs/adr/0008-goal-parts-declare-pieces.md); `docs/solver.md`, "One model"; owner,
2026-12-08): In hand moves onto it, then the pieces' board rules, then the goals the pieces
still miss (before the first deck search, `and` with In hand, Energy attached; then several
board parts in one `and` as a list of wanted Pokémon, with In play counts above 1 and a
Stadium in play: `docs/solver.md`, "Several board parts in one `and`", owner, 2026-12-09),
then the speed-up work, then the review. The speed-up session was held on 2026-12-09
(`docs/solver.md`, "The speed-up session"): draws count the cards no line rule plays or reads
as one number, a thinning option on the analysis, harmless-play limits that err high, an
estimated time left and a Too big that says why, and profiling; a second round on what is
kept apart before the first deck search follows those.

## M6c — The map of ways ☐
Spec: `docs/solver.md`, "The map of ways"; [ADR 0009](docs/adr/0009-solver-pillars.md) (the
solver's pillars), [ADR 0010](docs/adr/0010-the-map-of-ways.md),
[ADR 0011](docs/adr/0011-the-odds-are-a-range.md) (owner grill, 2026-12-11). Goes before the
rest of M6b and before M7: M6b's open tickets are mostly missed lines of the kind the map
removes. M8's engine work can go on beside it. Built beside the old solver, nothing pushed
until it has taken over.

In order: the by-kind count; the core with no draws, for the goal "X is Active"; draws and the
range, with a dev-only page; the owner's go-ahead on the trial's numbers; the other goals as
roots; free, costly and never for every play, with the thinning levels as a filter; the site
runs the map; the takeover check; the old line rules removed; the review.
[Tickets](https://github.com/tylrpage/porytools/issues?q=milestone%3AM6c)

## Work queue (tooling) ◐
The owner's batch workflow: tickets are GitHub issues, queued issues are built one at a time by
`tools/queue/queue.mjs`, and owner calls are parked and answered in `/queue unblock`
(`tools/queue/README.md`). Dev tooling, not part of the site. Next: the runner builds in its
own worktree. [Tickets](https://github.com/tylrpage/porytools/issues?q=milestone%3AQueue)

## M7 — Your play vs. best play ☐
- ☐ For each decision the player made in a turn: the odds after their play beside the best
  line found from before it ("You played Nest Ball first: 58%. Best line found: Ultra Ball
  first, 66%"), on request; the solver starts from any node, so a play no line rule proposes
  is valued from the node after it
- ☐ **[owner]** Review

## M8 — Full rules ☐
Prioritised by what analysis of real turns needs (the M6 unsupported lists show which).

**The engine parts card text needs come before the big card-writing run** (owner,
2026-12-10): a card file is written once, fully, so we never go back to cards skipped for a
missing rules layer when damage analysis comes. That means Knock Outs, prizes and promote
(with Knock Out history, "Knocked Out by damage from an attack", a re-attack after a promote),
non-flat damage, damage counters placed by effects and self-damage, the declared kinds
applied, and an attack's own damage rules (a second attack in one turn, "this attack does
nothing", ignoring Weakness and Resistance). Engine only: this-turn and setup analyses don't
read Knock Outs, so the solver doesn't change. Win and lose and the log-text audit can follow
later; no card file needs them. Design settled in the M8 grill (2026-12-10): `docs/engine.md`,
"Knock Outs, prizes and attacks (M8)".

Before the card run: the check ladder after every action, the damage order complete, Knock
Out queries and Prize-card modifiers, non-flat damage, an attack's own rules, damage counters
by effects, a second attack, damaged-by-an-attack triggers.
[Tickets](https://github.com/tylrpage/porytools/issues?q=milestone%3AM8)

Later:
- ☐ Win and lose beyond prizes and no Pokémon (deck-out, Sudden Death)
- ☐ **[owner + me]** Log-text audit of PTCG Live: per effect kind (and per card
  where Live has a one-off), the log lines it writes, in our own words in
  `docs/live-import.md`. Then the importer reads card effects by kind instead of learning
  each card from a real log; real logs stay as the tests that check it. Unblocked
  (2026-11-28): Live writes its log from generic match actions, one line template per
  kind, not per card (moved from M4, owner, 2026-11-29)
- ☐ Goal parts 5–6: Knock Out a chosen opponent's Pokémon (Can attack's pieces plus damage
  pieces, `docs/solver.md` "Can attack goal"); opponent's hand at most N cards
  at the end of your turn ("disrupt their hand": Iono, Unfair Stamp, Judge…)

## M9 — Cheats toolbox ☐
- ☐ Cheats (damage counters, cards to and from hands and zones, name an unknown card);
  asterisk downstream; the format's `cheat` action (Rust + TS types). Kept from the old
  Explore milestone, after the solver (owner, 2026-11-30); its uses scoped when we get here

## M10 — Opponent analysis ☐
- ☐ Assumed opponent list: built from the cards they showed plus the player's fills; an
  input to the analysis, never stored in the record (`docs/adr/0001-no-guesses-in-records.md`)
- ☐ Opponent combo odds ("Boss's Orders + 2 Energy next turn"), marked "based on an assumed
  list"
- ☐ Guessing the opponent's list from meta data: see Open questions

## Card coverage (continuous, from M4) ☐
- ☐ Meta ranking: a build step ranks card names by play in `data/test-decklists.json`, ships
  only the order (no counts or shares); runs once a day (scheduled, with a fresh fetch of
  the test decklists). Also orders card options in the UI (guess options, card pickers).
  Planned for M11 (with the real-deck suite, which reads the same test decklists). When it
  lands, fold the existing orders into it (owner, 2026-11-29): the card-file skill's local
  ranking script (`.claude/skills/card-file/SKILL.md`, step 1), and the card orders the UI
  works out on its own today (check the import's guess and print options, card pickers,
  and ties in the prize question's order, `web/src/replay/prizeOrder.ts`)
- ☐ Cards in ranking order: vanilla and templates generated, the rest written as drafts with
  tests; owner reviews in batches
- ☐ Every card supported (2,176 in `cards.json` today; the 50 test lists use 176 names)
- ☐ Test board for card review (internal page, not in the site's nav): card text, effect and
  its tests on a board; draft cards' "Not yet reviewed". **[owner]** reviews drafts in
  batches there. Moved from the old Explore milestone (owner, 2026-11-30)
- ☐ Live differences recorded in `docs/live-differences.md` as they turn up
- ☐ The M3.5 importer's per-card table moves into the card files

## M11 — Real-deck regression suite (internal) ☐
The site never shows meta data or decklists: users import their own lists. Real tournament
lists are only a test set.
- ☐ CI runs the native solver over the test decklists: no crashes, results stable across
  changes, a performance budget per deck
- ☐ Report which cards in the test decklists are unsupported, to steer card coverage
- ☐ Refresh `cards.json` and the test set automatically when sets release (a scheduled
  GitHub Action opening a PR; moved from M1)
- ☐ Meta ranking build step (from "Card coverage"; owner, 2026-11-29), folding in the
  existing card orders listed there

## M12 — Game recorder & replays ☐
- ☐ Tool to record a real game into the M3 format (manual entry UI first)
- PTCG Live log import moved up to M3.5; "Odds from here" is M6. The old M9 (mid-game
  analysis) is now M6–M8: analysis always runs on a node of a full record
- ☐ Shareable replay links

## Later
- ☐ A "before / after rotation" toggle on the site (the data already supports it; from M1)
- ☐ Share links that carry custom groups and questions (the decklist link already works;
  from M2)

---

## Open questions
- Guessing an opponent's list from meta data (M10): conflicts with "no meta information or
  other people's decklists" in `CLAUDE.md`. Likely shape: data on how card counts relate,
  without players, placements or shares, used only to suggest fills. Needs its own planning
  session (owner, 2026-11-30).
- Basic Energy spellings seen: PTCG Live `Basic {G} Energy SVE 1`, Limitless
  `Psychic Energy MEE`.
- Does pokemon-tcg-data add the next set (likely January)? If not, switch new sets to
  TCGdex.
