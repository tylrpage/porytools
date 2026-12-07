# porytools roadmap

No deadlines; ordered by dependency. Each milestone ends with something shippable on
porytools.com. Status: ☐ todo · ◐ in progress · ☑ done · ✗ cancelled.

---

## M0 — Foundations ☑
Repo, toolchain, and a live (empty) site.
- ☑ `git init`, remote `tylrpage/porytools`, `.gitignore`, MIT license, README with
  disclaimer
- ☑ Vite + React + TypeScript app; Vitest; oxlint (the Vite template's default, used in
  place of ESLint) + Prettier
- ☑ Monorepo layout: `web/` (site), `solver/` (Rust crate, added in M4), `data/` (card
  pipeline), `effects/` (card effect YAML; removed 2026-11-26 for Rust
  card files, `solver/src/cards/`)
- ☑ GitHub Actions CI: typecheck, lint, format check, test, build on every PR and push to
  `main`
- ☑ **[owner]** Cloudflare: add `porytools.com` as a zone, then switch the Porkbun
  nameservers to the two Cloudflare ones
- ☑ **[owner + me]** Cloudflare Pages project connected to the GitHub repo (build
  `web/`, root dir `web`, output `dist`, `NODE_VERSION=24`), custom domain, Web Analytics.
  Every push to `main` deploys.
- ☑ Site shell: header/nav, footer disclaimer, About page, 404

## M1 — Card data & decklist import ◐
- ☑ Build script (`web/scripts/cards/`, `npm run cards`): fetch pokemon-tcg-data, filter by
  legal regulation marks (`data/config.json`: `oldestLegalMark`, now `H`), emit compact
  `web/public/data/cards.json` (committed; one card per line for reviewable diffs)
- ☑ Set-code → data-ID mapping (upstream codes + aliases); reprint collapsing by game text
  (older prints legal through a reprint); basic Energy as one always-legal card per type
- ☑ One display print per card (newest regular rarity): promos, full arts and older prints
  map to it in the UI and (later) the solver; share links and exports keep the listed
  prints
- ☑ Print IDs follow PTCG Live (`TWM-128`), independent of the data source
- ☑ TCGdex adapter for sets pokemon-tcg-data lacks (MEE, MEP); fallback source if it
  stops adding sets (pokemon-tcg-data is deprecated; Scrydex ruled out: paid, no
  redistribution)
- ☑ `data/overrides.json`: patches for upstream gaps (4 so far) + new sets/cards
- ☑ Decklist parser: PTCG Live export + Limitless text; errors with line numbers;
  60-card / 4-copy (by name) / 1-ACE-SPEC / Basic Pokémon / legality validation
- ☑ Deck view page (`/deck`: grouped Pokémon / Trainer / Energy, counts, problems)
- ☑ Decklist ↔ URL encoding (`/deck?d=2.4_TWM-128…`, versioned, prints as listed)
- ☑ Decklist remembered in localStorage, shared by `/deck` and `/odds` (survives
  navigating away and reloads; opening a share link replaces it)
- ☑ **[owner]** Review: overrides approved, PTCG Live import worked
- ☑ Real-decklist test set (`npm run fetch-decklists` → `data/test-decklists.json`):
  decklists only, from top Limitless archetypes, for internal tests; all 50 parse and
  validate
- ☑ Card images: `cards.json` has one small-image URL per card, linked, never hosted.
  TCGdex scans (~15 KB webp) of the best print that has one (display print first), checked
  to exist at build time (`scripts/cards/images.ts`); pokemontcg.io as fallback; Scrydex
  links dropped (terms not cleared). 2156 TCGdex, 1 fallback, 19 MEP promos without a scan
- ☑ Backup image URL (`imageBackup`, pokemontcg.io) for cards whose scan is on TCGdex, tried
  when TCGdex fails to load (2026-11-28 outage: every scan 503). 1533 cards have one; the
  newest sets (ASC, POR, CRI, PBL, DLR, 30C) and MEP don't, since the source only links
  Scrydex for them. The build now stops on TCGdex errors other than 404, and
  `--known-scans` rebuilds without checking TCGdex
- ☑ Hover / tap a card name to see the card (`CardName`) in the odds and deck tables;
  faint dotted underline marks it
- ☐ Refresh `cards.json` automatically (scheduled GitHub Action opening a PR) when sets
  release
- ☐ Later: "before / after rotation" toggle on the site (the data already supports it)

## M2 — Probability calculators (first public release) ☑
All exact math in pure TS (`web/src/odds/`), unit-tested against brute force on small decks,
closed-form hypergeometric values, and Monte Carlo; timed over the 50 real test decklists.
One engine deals hand, prizes and draws together (exact counting over "piles" of cards),
so every number below is exact.
- ☑ Mulligan chance (opening-hand odds and expected mulligans dropped in review: the
  opening hand only matters for mulligans)
- ☑ Opening hand **conditioned on no mulligan** (the opener always has a Basic); a toggle
  switches to plain first-7 odds
- ☑ Prizes: P(n copies prized), P(all copies prized), per-card table
- ☑ By-turn-N: P(seen card/group by your turn N) (prized cards can't be drawn; both
  players draw on their first turn, so turn order doesn't change these odds)
- ☑ Card groups: built-ins (Basic Pokémon, Pokémon, Supporters, Items, Tools,
  Stadiums, Energy, Basic Energy) and custom groups; questions over several cards and
  groups, as "and" of parts with "or" alternatives: (A or B) and C
- ☑ **[owner]** First review: no opening-hand column (it only matters for mulligans),
  turns start at 1, both players draw on turn 1, no draw-Supporter group
- ☑ Card order everywhere (`deck/order.ts`): sections, then count and name; Pokémon in
  evolution lines, basic first, lines by total copies
- ☑ **[owner]** Design guidelines (`docs/ux-guidelines.md`) and requested changes;
  polish checked on a real phone (iPhone Safari); owner accepted the milestone
- ☐ Later: share links that carry custom groups and questions (the decklist link already
  works)

## M3 — Game state & event-log format (design with owner) ◐
The foundation for the solver output, replays, and mid-game analysis.
- ☑ Design session (2026-11-24): spelled-out changes are the truth (no card effects needed
  to fold); per-record viewpoint (player or all-seeing, projectable); tree of nodes for
  branches; state = table + history, everything else is a query; one global turn number
  (UI shows "Your turn N"); attacks by position; instances only while trackable (deck =
  pool, shuffle ends instances); `guessed` / `inferred` flags (`guessed` dropped in M3.5);
  no usernames
- ☑ Spec (`docs/game-format.md`) with worked examples: opening setup, a T1 with a branch,
  and a real PTCG Live game hand-converted (tests the format against Live's partial info).
  Includes the **state and query registry** (every stored fact and query, and which cards
  need it). **[owner]** reviewed
- ☑ Rust crate (`solver/`) builds native + WASM (`wasm-pack`, `npm run wasm`; `npm run
  build` builds it first, installing Rust on CI / Cloudflare Pages); the site loads it
  (`web/src/game/solver.ts`, tested from Vitest). CI: rustfmt, clippy, `cargo test`, TS
  types current. Claude Code hooks: rustfmt on edit, clippy at stop (moved up from M4)
- ☑ Rust types (serde) + TS types generated with `ts-rs`; fold, consistency check (all
  branches), projection; tests: round trip, fold and projection over the spec's examples and
  the owner's full Live game (`solver/tests/fixtures/`), plus bookkeeping and error cases
- ☑ **[owner]** First deploy with the WASM build (Cloudflare installs Rust fine)
- ☑ WASM size checked: 440 KB, 140 KB gzipped, ~110 KB brotli (what Cloudflare sends).
  About a third is serde buffering for the record format's flattened, `type`-tagged JSON.
  `opt-level = "s"`/`"z"` saves only ~15–20% compressed and would slow the future solver,
  `wasm-opt -Oz` and parsing via `serde_json::Value` save nothing, so it stays as is.
  Revisit in M4 if needed (e.g. a separate small build for the viewer)
- ☑ Minimal replay viewer (`/replay`, `web/src/pages/Replay.tsx`): sample records (the Rust
  fixtures) or a pasted one; first / back / next / last buttons and a slider; the current
  event with its changes; the board as text for both players (Active and Bench with HP,
  conditions and attachments, hand, deck, prizes, discard, Stadium); an event list by turn
  ("Your turn 2"), with buttons to switch to a branch and back; all-seeing records can be
  shown as either player sees them (projection); `check` errors listed. The page is a lazy
  route, so only it downloads the WASM
- ☑ Visual replay viewer designed with the owner (2026-11-24): `docs/replay-viewer.md`
- ☑ Visual replay viewer (replaces the text board), per `docs/replay-viewer.md`
  (`web/src/pages/Replay.tsx`, `web/src/replay/`):
  - ☑ Full-width page, toolbar (samples, paste dialog, Viewpoint, `check` count),
    automatic horizontal (log column) / vertical (Log sheet) views
  - ☑ Board: playmat layout in our own look, card images and CSS backs, Pokémon with
    damage, Energy, Tools, evolution edge and conditions; Bench up to 8; two-wide Stadium;
    prize fan; piles and hands (scrolling hand) with card lists; close-up on tap;
    highlight + caption for the current action; aria labels
  - ☑ Log: chronological by turn, thumbnails, player colours, changes behind a chevron,
    `guessed` / `inferred` tags, branches
  - ☑ Timeline: turn segments, KO and branch markers, draggable position; turn jumps and
    keyboard keys
- Owner feedback on the replay viewer (desktop and phone, both views, wording):
  - ☑ Round 1 feedback (9 layout items; one not reproduced): `docs/replay-feedback.md`
  - ☑ Round 2 feedback (9 items): same file
  - ☑ Round 3 feedback (4 items): same file
  - ☑ Round 4 feedback (8 items, iOS Safari): same file

## M3.5 — PTCG Live log import ☐
Paste a Live log and your decklist, settle what the log doesn't prove, watch the game.
Spec: `docs/live-import.md`; no guesses in records: `docs/adr/0001-no-guesses-in-records.md`.
- ☑ Design session with the owner (grill, 2026-11-25): spec, ADR, glossary (Live log,
  Import, Guess, Settle, Session), UX rule for board questions
- ☑ Format: remove `guessed` / `alternatives` (Rust types, TS types, Log tag); optional
  `lookAtDeck` contents; `has_seen_deck` query (`solver/src/game/queries.rs`).
  `ptcgl-game.json` settles Dunsparce as PRE-79 (**[owner]** confirm, or say JTG-120)
- ◐ Fixtures: the owner's Live logs under `solver/tests/fixtures/live/`, usernames replaced
  (`flead-nszoro.txt`, `mlucario-ceruledge.txt` with the lists played; **[owner]** sends more).
  18 Alakazam games (`alakazam-*`, 2026-11-27) all import end to end with their lists
  (`solver/tests/alakazam_logs.rs`); `alakazam-dragapult` is a Sample
- ☑ Rust importer (`solver/src/import/`, WASM `import_live` / `is_live_log`, wrapped in
  `web/src/game/solver.ts`): sentences → actions, rule-implied events, whole-log
  inference (forwards and backwards), the remaining guesses as questions, re-inference per
  answer, decklist check, stop at the first unreadable line or contradiction. Imports
  `flead-nszoro` end to end; the Zorua evolve is settled by the log
  - ☑ The prize question (`prize_question`): the prizes you took, and what each unknown one
    could be, with counts, checked against the whole game. `ImportInput.prizes` holds only
    the filled-in ones
  - ☑ The decklist played in `flead-nszoro` (with it the log proves everything: no
    questions). Print questions stay for copies that only sat in your hand (owner)
- ◐ Per-card importer table (`solver/src/import/table.rs`): the cards in `flead-nszoro`;
  whole-deck searches from card text; Festival Lead's second attack; and from
  `mlucario-ceruledge`: Retreat Costs logged under the retreat, a look at the top's discards
  (Explorer's Guidance), heals and Energy to the hand (Wally's Compassion). From the
  `alakazam-*` logs: your kept hand after a mulligan (never listed: filled in from what the
  game shows of it, or read if a log lists it), "took 2 mulligans", Energy
  and Tools that trigger ("was activated": Telepathic, Enriching, Lucky Helmet, Ignition,
  Risky Ruins), Run Away Draw and "played Dudunsparce", Psychic Draw on the Pokémon just
  evolved, Rare Candy, Strange Timepiece, Sacred Ash, Special Red Card, effect attaches from
  hand / discard / deck / another Pokémon, counters put and moved (Live's wrong-owner text),
  coin flips, Tool-granted attacks, a self-KO (Cursed Blast), a Tool's "+100 HP" in the KO
  check, prize wins. Recon Directive's other card, Ruler's Roar's rest and Ciphermaniac's
  Codebreaking go on the deck's bottom or top (M5 06). Still to come: Special Red Card's
  hand on a known deck bottom (it goes back to the pool for now), what can change a clue
- ◐ `/replay` import flow: empty state with a Live log zone (log + decklist, a Sample
  dropdown filling both) and a Game record zone (its samples), file open, detection; question banner
  (Back, count, Show board / Show question, Next/Finish, Start over); options panel in the
  board's place (the card in question outlined on the board) and board picks, both
  with Confirm in the close-up; Copy record; "doesn't know these cards yet" note; session
  saved in the browser, Start over with confirmation
  - ☑ The prize question (last since round 5: the whole game shown, filled-in prizes are
    ones you didn't take, options sorted by unseen copies then the odds order): six cards
    (taken face up), fill in from the options, Make unknown, skippable
  - ☑ The opponent's prints question up front (round 5, #18): "Which Charcadet prints did
    the opponent play?", multi-select; one pick settles every copy
  - ☑ Report a problem everywhere in an import (banner, finished toolbar, stop note, "None
    of these" in option lists): note + Copy bug report, sent to the owner (no GitHub issue link)
  - ☐ "From the log" prizes proven without being taken
  - ☑ Which Pokémon used an Ability isn't asked when it doesn't matter (text never says
    "this Pokémon"); a once-a-turn Ability can't be used twice by one Pokémon, nor "more
    than 1 Lunar Cycle Ability each turn" twice by one player; the board marks "Ability
    used" until the turn ends
  - ◐ Board picks on a real log: `mlucario-ceruledge` asks which of two Mega Lucario ex got
    an Energy and which was promoted (Rust test); **[owner]** try them in the UI
- ◐ Question and clue test set (grill, 2026-11-26; `docs/live-import.md`, Tests): a
  hand-written question logs (split by kind) asking every kind of question (dev-only samples, regression tests,
  Back test), inference pairs for every clue, and the spec's missing clues (attack cost,
  Resistance, damage type, Retreat Cost, legal evolve and Tool targets, clues blocked by
  what could change them). **[owner]** check the question logs and the Back flow in the UI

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
- ☑ **[owner + me]** Cross-check session first: `docs/engine.md`'s loop and effect kinds
  against how PTCG Live plays; notes in our own words into `docs/engine.md`. Done
  against Live 1.44.0 and the rulebook (2026-11-28):
  check ladder, trigger points, modifiers, turn limits, turn phases and effect durations,
  Pokémon identity, copied attacks. Owner rulings on promote order and cards whose effect
  would do nothing are in. The Pichu sessions pass was dropped (owner, 2026-11-28): the Live
  cross-check already covers them
- ☑ **[owner + me]** `/to-tickets` for M4 (2026-11-28): 17 tracer-bullet tickets in
  `docs/tickets/m4/`, each with its test seams. Owner calls: setup stays one ticket; the
  placeholder Pokémon is never Knocked Out; the passive opponent never mulligans (60
  unknown cards, the placeholder outside them); engine output reaches the viewer as a
  Sample; Nest Ball has rotated, so the first cards are below; Weakness, Resistance,
  Special Conditions and Checkup move up from M6; `cheat` moves to M5
- ☑ [01: Card data shared by the importer and the engine](docs/tickets/m4/01-shared-card-data.md) — blocked by none. `solver/src/card_data.rs` (moved from the importer), plus printed attack damage (`Damage`: flat, +, ×, −) and the Rule Box (ex, Mega ex)
- ☑ [02: Setup against the passive opponent, as a replay Sample](docs/tickets/m4/02-setup-passive-opponent.md) — blocked by 01. `solver/src/engine/`: the engine session (steps, choices, chance rolled or called, commands with reasons, step limit) plays the rulebook setup; the placeholder comes out of the passive opponent's 60-card deck (owner ruling, 2026-11-28: 59 unknown cards plus the placeholder; extra mulligan draws stay in hand, no Benching them during the setup; player 0 calls the coin flip); `called` on nodes; the "Setup against the passive opponent" Sample (rewritten by `cargo test`; extended in 03)
- ☑ [03: A first turn through a first attack with a vanilla Pokémon](docs/tickets/m4/03-first-attack.md) — blocked by 02. `solver/src/engine/turn.rs`: the draw for turn (deck-out loses), Bench a Basic, the once-per-turn attachment (`energy_attached_this_turn`), vanilla attacks by position with cost and first-turn checks, base damage, attacking ends the turn, the passive opponent's draw-and-end turns; the Sample is now "Passive opponent: setup to a first attack" (`engine-sample.json`)
- ☑ [04: Evolving and retreating](docs/tickets/m4/04-evolve-retreat.md) — blocked by 03. `Evolve` (by name onto the top card; `FirstTurn`, `PutIntoPlayThisTurn`, `EvolvedThisTurn`, `DoesNotEvolveFrom`) with the `entered_play_turn` / `last_evolved_turn` queries; `Retreat` (once per turn, `retreated_this_turn`; a `RetreatCost` choice of which Basic Energy when there's more than the cost; `RetreatCostNotMet`); the Sample is now "Passive opponent: evolve, retreat, attack" (seed 2151)
- ☑ [05: Card DSL v0 with Ultra Ball and Poké Pad](docs/tickets/m4/05-card-dsl-ultra-ball-poke-pad.md) — blocked by 03. `solver/src/cards/`: the `card!` DSL (scripts of plain-data steps, `only_if` costs → `ConditionNotMet`), `PlayCard` for Items (pending → effect → discard), search with a `Search` choice by print after `lookAtDeck`, reveal, shuffle; Ultra Ball and Poké Pad as draft card files with their tests
- ☑ [06: Buddy-Buddy Poffin and Switch](docs/tickets/m4/06-poffin-switch.md) — blocked by 05. Searches onto the Bench up to its limit, `basic_pokemon()` and `.hp_at_most(n)` filters, `switch_active()` with a `Benched` choice, `WouldHaveNoEffect` from public information (full Bench, empty Bench, empty deck: also Ultra Ball and Poké Pad); draft card files with their tests
- ☑ [07: Supporters with Lillie's Determination](docs/tickets/m4/07-supporters-lillies-determination.md) — blocked by 05. `supporter:` card files; one Supporter per turn (`SupporterAlreadyPlayed`, `supporter_played_this_turn`), none on the first player's turn 1 (`FirstTurnGoingFirst`); `shuffle_hand_into_deck()`, `draw(n).instead(m, prizes_remaining(6))` (a chance); Lillie's Determination as a draft card file
- ☑ [08: Boss's Orders](docs/tickets/m4/08-boss-orders.md) — blocked by 07. `switch_in_opponents_benched()` (an `OpponentsBenched` choice, one `switch` on the opponent's side, their old Active's Special Conditions cleared); `WouldHaveNoEffect` with no opponent Bench, so never legal against the passive opponent; tested against a known opponent deck (`testing::against`); Boss's Orders as a draft card file
- ☑ [09: Rare Candy](docs/tickets/m4/09-rare-candy.md) — blocked by 04, 05. `evolve_skipping_stage_1()`: an `InPlay` choice of Basic, an `Evolution` choice of Stage 2 (one per print), one `move` onto the stack in the `playCard`; the `Evolve` timing rules shared; `ConditionNotMet` on your first turn, on a Basic put into play this turn, or with no Stage 2 in hand for a Basic in play; Rare Candy as a draft card file
- ☑ [10: Activated Abilities with Dudunsparce](docs/tickets/m4/10-abilities-dudunsparce.md) — blocked by 04, 05. `UseAbility` commands from `ability:` card files (`once_per_turn` → `AbilityAlreadyUsed`, `NoAbility`); `when(drew_any(), …)` and `shuffle_this_pokemon_into_deck()`; a missing Active is promoted (a `Promote` choice with 2+ Benched), no Pokémon left loses (`noPokemon`); `WouldHaveNoEffect` with an empty deck (owner, confirmed 2026-11-29); `ability_uses_this_turn` now follows Rare Candy's `move` onto the stack; Dudunsparce as a draft card file
- ☑ [11: Triggered effects with Meowth ex](docs/tickets/m4/11-triggers-meowth-ex.md) — blocked by 05. `solver/src/engine/trigger.rs`: triggered Abilities waiting are worked out from the history (fired by the latest action, less those used or declined since) and resolve before the check ladder; `.when_played_from_hand_to_bench()` (a `playBasic`, never an effect or the setup), `.may()` (a `May` choice; only a yes writes `useAbility`), `.only_one_per_turn_named("Last-Ditch")` (`NamedAbilityUsed`); a `TriggerOrder` choice for several at once; `TriggeredAbility` for a `UseAbility` of one; Meowth ex and Precious Trolley (Poffin can't bench a 170 HP Meowth ex) as draft card files
- ☑ [12: Weakness and Resistance](docs/tickets/m4/12-weakness-resistance.md) — blocked by 03. `attack_damage` in `turn.rs`: base damage, Weakness ×2 (the defender's top card against the attacker's types), Resistance −30, not below 0 (no `damage` change at 0); `solver/tests/engine_damage.rs`. Meditite (SCR-77, Beat) stood in for Gligar until ticket 13 gave Poison Jab its effect; both tests stay
- ☑ [13: Special Conditions from attacks](docs/tickets/m4/13-special-conditions.md) — blocked by 04, 05. Attack effects in card files (`attack "Name": script`, damage first, then the script); `opponents_active_is_now(…)`, `flip_a_coin().if_heads(…)`; card files for Gligar, Fuecoco, Exeggcute, Zeraora, Mr. Mime; `Asleep` / `Paralyzed` rejections for attacking and retreating; Confused flips first (tails: 3 counters on itself, nothing else); `solver/tests/engine_conditions.rs`
- ☑ [14: Pokémon Checkup](docs/tickets/m4/14-pokemon-checkup.md) — blocked by 13. After every `endTurn`, one `checkup` action (only when it does something): Poisoned 1 counter, Burned 2 then a flip, Asleep a flip, Paralyzed ends after its owner's next turn (`paralysis_ends`); flips rolled or called; damage piles up (no KOs yet); the "Special Conditions and Pokémon Checkup" Sample (`engine-conditions.json`, Gligar vs Fuecoco, both decks known)
- ☑ [15: Vanilla and template generator](docs/tickets/m4/15-vanilla-template-generator.md) — blocked by 03, 05. `solver/src/cards/generated.rs`: worked out at run time from the card data, nothing built into the WASM; `cards::status` (`Supported(Verified | Draft)` / `Unsupported`, the seam for ticket 16), `cards::attack_script` (card file → vanilla → template; the engine's one rule for `AttackUnsupported`), `cards::energy_provided`; 307 vanilla Pokémon and 8 Basic Energy supported and verified; the Special Condition template ("Your opponent's Active Pokémon is now Poisoned." and the like, exact text only: 77 attacks, 27 more Pokémon); card files win (Gligar stays a draft)
- ☑ [16: Unsupported cards and the support and review status on the site](docs/tickets/m4/16-unsupported-and-status.md) — blocked by 05. Blank Items and Supporters (the Supporter still counts), Tools onto a Pokémon with room (`tool_limit`), Stadiums (one a turn, `SameStadiumInPlay`, the old one discarded); per part for Pokémon (`AbilityUnsupported`, `AttackUnsupported`, supported attacks work); `cargo test` writes `web/public/data/card-support.json` (CI checks it); the replay viewer badges unsupported cards (board, log) and the close-up names the parts without an effect or says "Not yet reviewed"
- ☑ [17: Card authoring skill](docs/tickets/m4/17-card-authoring-skill.md) — blocked by 06–15. Skill written (`.claude/skills/card-file/`, `CLAUDE.md` points to it); fresh-session test passed: Night Stretcher (its gaps fixed in the skill, plus `testing::with_in_discard`); no partial card files (owner, 2026-11-29; Zeraora and Mr. Mime kept as tests of their attacks)
- ☑ [18: Searching the deck with unknown prizes](docs/tickets/m4/18-search-unknown-prizes.md) — blocked by 05 (added 2026-11-28 with the owner). A search of a deck the session doesn't know starts with a `Prizes` chance over the `unseen` cards: rolled or called (the solver: `lookAtDeck` with the rest as `contents`, later searches plain choices) or `assume()` (Explore: every unseen copy offered, no `contents`); `Chance::probability` (hypergeometric for prizes, in order for draws); known pools (all-seeing, all six filled in) unchanged; `testing::as_you_saw_it`, and card tests check projections too
- ☑ **[owner + me]** `/code-review` (2026-11-29), in three parts (engine and game state, cards,
  web) over M4's commits. Fixed: the turn after an imported Knock Out or promote, Rare Candy
  with no Stage 1 in the card data (`cardDataFor`), pages that broke without the support
  file (now `card-support.json`, loaded only by Explore and the solver), Ability uses after
  a Pokémon leaves play (limits by name go by the Ability's name; once per Pokémon resets
  when it's played again, and evolving makes a new Pokémon), attachments named by the
  bottom card, an attack's switch with an empty Bench (Abra MEG-54 as its test), the backup
  image prefetched only after TCGdex fails. A draw from a deck with known top cards stops
  as unsupported until M5. Owner accepted M4 (2026-11-29); the log-text audit moved to M6 (now M8)

## M5 — Replay knowledge ☐
Direction (owner, 2026-11-30, `docs/adr/0003-analysis-not-explore.md`): the replay view
shows everything the player could have known at a node. This milestone covers what can be
inferred without the solver. Replaces the old M5 (Explore).
- ☑ **[owner + me]** UX session (2026-11-30): `docs/replay-viewer.md`, "Knowledge".
  Analysis (M6) is a Log | Analysis tab in the log's place; knowledge stays on the board
- ☑ **[owner + me]** `/to-tickets` for M5 (2026-11-30): 7 tickets in `docs/tickets/m5/`.
  Owner call: Both players shows each side as its owner knew it
- ☑ [01 Prizes face down until your first deck search](docs/tickets/m5/01-prizes-face-down.md)
  (the replay knowledge query's first slice) · blocked by none. `solver/src/game/knowledge.rs`:
  `knowledge(record, node, viewer)` → `Knowledge` (per player; `prizes` face up with their
  print only where the viewer knew them), WASM `knowledge`, read by the replay viewer for the
  prize stack and list ("Order not known"); Player 1 / Player 2 of all-seeing records too
  (Everyone unchanged until 04); a Live search that finds nothing now records its
  `lookAtDeck`; the log no longer names prizes as they're set out
- ☑ [02 Your deck and prize lists: Known in your deck / Not seen yet](docs/tickets/m5/02-deck-and-prize-lists.md)
  · blocked by 01. `SideKnowledge.own_deck` (`OwnDeck`: `known_in_deck`, `not_seen_yet`, the
  deck / prize split) from the prize candidates query (`game/knowledge/own_deck.rs`, a walk
  of the owner's projection: cards seen going into the pool after the prizes were set, less
  one per card of that print drawn from it); the deck and prize lists show Top, Known in your
  deck, Not seen yet ("51 cards: 45 in your deck, 6 in your prizes"), Bottom, Known in your
  prizes, "Order not known", one group as the only title; the deck list never reads the
  folded state's contents (a Live import's filled-in prizes no longer show by subtraction)
  - Owner feedback (2026-11-30): "Not seen yet" mixed two unknowns (prizes not seen yet, and
    prizes a Live log never names). After your first deck search nothing is Not seen yet:
    the prize list is one group, Known in your prizes, the unnamed ones face down in it; the
    deck list's cards around them are **In your deck or prizes** ("26 cards: 24 in your
    deck, 2 in your prizes", "The log doesn't say which are prizes"; `OwnDeck.in_deck_or_prizes`,
    split now `split_deck` / `split_prizes`). Prize lists no longer say "Order not known"
    (prizes have no order that matters). Tested at mlucario-ceruledge's turn-2 Cosmic Beam
  - Owner feedback (2026-11-30, later): the deck doesn't split around unnamed prizes; they
    count in Known in your deck (`OwnDeck.unnamed_prizes`, "Includes 2 prizes the log
    doesn't name"; `in_deck_or_prizes` is gone), as the solver counts them in the deck.
    "Order not known" only beside a known Top or Bottom. Pile lists are one size (wide on a
    desktop, a minimum height). Import questions have **Skip** (first options that make a
    valid game, explained on hover)
- ☑ [03 The opponent's deck list: In their deck or hand / Seen this game](docs/tickets/m5/03-opponent-deck-list.md)
  · blocked by 01. `SideKnowledge.opponent_deck` (`OpponentDeck`: `in_deck_or_hand`,
  `seen_this_game`) on a single viewer's opponent's side, from `game/knowledge/opponent_deck.rs`
  (a walk of the viewer's record);
  the opponent's deck list shows Top, Bottom, In their deck or hand ("Order not known"), Seen
  this game; every pile with no known order says "Order not known" (was "Any order"). Tested
  on Festival Lead's mulligan and Poké Pad, alakazam-gengar (a searched card through Lillie's
  Determination), alakazam-mlucario-2 (Special Red Card), a hand-made Iono, and the
  four-copy rule over every real log
  - Owner feedback (2026-11-30): groups by print, not name, since a record holds settled
    prints (the names-by-print argument is gone from `opponent_deck` and the WASM
    `knowledge`). Grouping by name had hidden an importer bug: alakazam-mirror's opponent
    mulligan Alakazam defaulted to TWM-82 while their four later ones were MEG-56. The
    importer now treats more than 4 cards of a name (Basic Energy aside) as a contradiction
    (`build::check_copies`, backtracking only to choices about that name), so it's MEG-56 and
    not asked; tested on alakazam-mirror, and no real log gives a player more than 4 of a name
- ☑ [04 Viewpoint "Both players"](docs/tickets/m5/04-both-players-viewpoint.md) · blocked by 01.
  The menu's Everyone is now Both players; `knowledge_for(record, node, Viewpoint)`
  (`Player(p) | Both`, WASM `viewer` `undefined` = Both) takes each side's `SideKnowledge`
  whole from its owner's knowledge; the board composes each side of its owner's projection
  (`bothPlayers`), so hands are face up, prizes and unsearched decks as their owner knew them;
  the log never names prizes as they're set out
- ☑ [05 Known deck top and bottom in the fold and engine](docs/tickets/m5/05-known-top-and-bottom-draws.md)
  · blocked by none. A draw takes the known top cards, then the pool (the only chance: a
  `Cards` chance for the pool's part), then the known bottom cards from the top down, in the
  fold and the engine; no more unsupported stop for known tops or a short pool
- ☑ [06 The importer records tops and bottoms again](docs/tickets/m5/06-importer-tops-and-bottoms.md)
  · blocked by 05. From the effect's text: a look's rest on the bottom (Recon Directive,
  Ruler's Roar), a search's cards on top (Ciphermaniac's Codebreaking), unknown until the
  next shuffle; draws and looks take known tops, then the pool, then known bottoms, as the
  fold does. Special Red Card's hand still goes to the pool
- ✗ 08 The 4-copy backtracking goes back to exactly the choices that touched those copies
  **Closed, not planned** (owner, 2026-12-06): no real log hits either hole; the ticket text
  is in git history (`aef5e9b`, `docs/tickets/m5/08-...`); reopen as a new ticket if one does. Was parked (2026-11-30): tracking which choices
  touched each card, done simply, blames 22 of 25 choices on alakazam-mirror; the ticket
  has both known holes, what was tried and the ways forward. Landed: `Backtrack::next` with
  tests on made-up choice points, behaviour unchanged. Running out of passes says so and
  keeps options it couldn't rule out, and `MAX_PASSES` is 200,000
- ✗ **[owner]** 07 Review: merged into the
  M6a review ([M6a 10](https://github.com/tylrpage/porytools/issues/19)), owner 2026-12-06

## M6 — Solver: Odds from here ☑
Spec: `docs/solver.md`. Before the full rules: it shows whether the idea works and which
cards to support next (owner, 2026-11-30). Unsupported cards are treated as blank and
listed.
Closed (owner grill, 2026-12-03): the exhaustive expectimax never finished real turns (node
44), so the solver moves to line rules and draw groups in M6a (ADR 0004). What's built stays
as the tests' reference; the unfinished tickets are cancelled (✗), each with its reason.
- ☑ **[owner + me]** UX session (2026-11-30): "Odds from here" (New from a decklist on the
  start screen, node 0 of a new record), the Analysis tab, goal builder, line tree, Studies
  and notes (Copy Study and Start over in the toolbar, Paste a Study only on the start
  screen). `docs/replay-viewer.md` "Analysis, Studies and notes", `docs/ux-guidelines.md`
  "Analysis and Studies". Unnamed prizes count as in the deck (they never lower a line's
  odds; `docs/engine.md`)
- ☑ **[owner + me]** `/to-tickets` for the rest of M6 (2026-11-30): tickets 02–18 in
  `docs/tickets/m6/`. Owner call: a goal is checked once, at the end of the horizon's turn
  (when the player would attack or end it); "Rare Candy in hand" doesn't count a played
  Rare Candy
- ☑ **[owner + me]** Grill (2026-11-30): draws from an unknown deck as a chance, no range,
  Studies and notes (`docs/solver.md`, `docs/engine.md` "Draws from an unknown deck",
  `GLOSSARY.md` Study and Note)
- ☑ [01 Draws from your unknown deck as a chance](docs/tickets/m6/01-draws-from-an-unknown-deck.md)
  · blocked by none. A `Cards` chance over only the cards drawn, odds from `own_deck` (Known
  in your deck certain, the rest out of Not seen yet); unnamed prizes count as in the deck
  (UX grill: they never lower a line's odds; a search finds any unseen card; deck-out still
  goes by the real deck count, owner 2026-11-30); the search's `Prizes` chance only from
  Not seen yet; setup from your view. Done (2026-11-30):
  `Chance.unknown` (`UnknownDeck`: Known in your deck and the deck's size; `probability`,
  `call` and `roll` weigh known copies 1/D and Not seen yet copies (D − known)/U of that),
  `own_deck` read with the action in progress included (Lillie's shuffle-back counts before
  its draw), `Session::new_game_from_your_view` (opening hand and mulligans as chances, prizes
  face down); tests in `solver/src/engine/unknown_deck.rs` and
  `solver/tests/engine_unknown_deck_import.rs`
- ☑ `Session::assume()` removed (Explore's way to skip the prize chance; the solver prices
  it), 2026-11-30
- ☑ [02 Whatever is open in /replay is a Study](docs/tickets/m6/02-study-is-whats-open.md) · blocked by none. Done
  (2026-11-30): `Study` and its code in `web/src/replay/study.ts` (`encodeStudy` /
  `decodeStudy`: versioned JSON `porytools-study`, lz-string; a bare record opens as an empty
  Study; an unknown version is refused; `studyHasWork` is false until notes and goals); the
  session keeps `{ kind: 'study', study }` (old `record` saves migrate); start screen
  **Paste a Study** replaces Game record; toolbar **Copy Study** and **Start over** (a
  finished import copies a Study too); Start over asks only when `studyHasWork`, so an import
  in progress closes at once
- ☑ [03 Notes on main-line nodes](docs/tickets/m6/03-notes.md) · blocked by 02. Done
  (2026-11-30): `Study.notes` (`StudyNote`: record node and text, 500 characters, read back
  well-formed and cut to the limit; still version 1, a code with no notes opens as before);
  `NoteBox.tsx` (editor with the count from 450, text with Edit and Delete); the log's
  chevron holds **Add note** on main-line entries only (`Log`'s `noteBook`), the note shows
  under the entry with a labelled note icon, the timeline has a note marker; a finished
  import keeps its notes on the session; `studyHasWork` counts notes, so Start over asks first
- ☑ [04 New from a decklist: the node 0 board](docs/tickets/m6/04-new-from-a-decklist.md) · blocked by 02. Done
  (2026-11-30): WASM `new_game(cards, decklist)` (`Session::new_game_from_your_view`, a
  record with no nodes that passes `check`; `solver.newGame` in TS); the start screen's
  **New from a decklist** zone between the other two (filled from the deck last typed on the
  deck or odds page; parse problems say why, and a list that isn't 60 cards with a Basic
  doesn't open; other deck rules show but the game uses the list as written); the node 0
  board (`isNewGameFromYourDecklist`: the passive opponent's area is only their name, laid
  out hidden so the board keeps its size; caption and log entry "New game from your
  decklist"); the log's start entry now sits under Setup and takes a note (`StudyNote.node`
  `null` is the start, with its timeline marker); the odds page's **Odds from here →**
  (`/replay?new`) opens the start screen with Open focused, through Start over's confirm when
  the Study has work
- ☑ [05 First odds: "In hand" goals by the end of this turn](docs/tickets/m6/05-first-odds-in-hand.md)
  · blocked by none. Done (2026-11-30): `solver/src/solver/`, `odds(cards, record, node, goal,
  horizon)` → `GoalOdds` (`AlreadyTrue` | `Odds`), WASM `odds`; `Goal` (`InHand` of a
  `CardGroup`, names and prints, `And`, `Or`), `Horizon::ThisTurn`. Expectimax on the record
  projected to the turn player: at their commands the best of checking the goal now (attack
  or end the turn) and every other legal command, at choices every set of picks, at chances
  `Chance::outcomes()` (new: a draw or the `Prizes` chance as one outcome per set of prints).
  Oracles in `solver/src/solver/tests.rs`: a brute force over a 16-card deck that knows the
  cards from their text (before and after the draw, five goals with `and` / `or`), and the
  closed form on a deck with no search or draw cards
  - Timing (release, one core, no budget yet; `solver/tests/solver_timing.rs`, the
    mlucario-ceruledge import): your turn 4 after the draw (Ultra Ball, Meowth ex to find
    Lillie's Determination; 32 cards in the deck), "Solrock and Riolu in hand": **not
    finished after 25 minutes**. Turn 8 (Fighting Gong, 20 cards in the deck), "Mega Lucario
    ex": not finished after 3 minutes. Turn 16 (Poké Pad, 11 cards in the deck): 0.45 s,
    8,546 positions. About 20,000 positions a second on a real record, 120,000 on the tiny
    deck (before its draw: 1.0–1.4 s, 140,000–190,000 positions a goal). The blow-up is
    Lillie's 8-card draw (hundreds of thousands of sets of prints) times every order of the
    turn's other commands, copies not collapsed: what tickets 10 and 11 are for
- ☑ [06 The Analysis tab](docs/tickets/m6/06-analysis-tab.md) · blocked by 02, 05. Done
  (2026-11-30): **Log | Analysis** tabs in the wide view's log column (Log first, Analysis
  for New from a decklist, then the pick remembered), a second bottom button **Analysis**
  opening a full-height sheet on a phone; `replay/Analysis.tsx` (this node's goal cards,
  **Add a goal**, the builder open when there are none), the builder sharing the odds page's
  rows (`components/ConditionRows.tsx`) with only In hand and This turn
  (`replay/goals.ts`: rows → `Goal`, prints of every reprint, and the goal in words);
  `game/analysis.ts`, a queue over workers (`analysisWorker.ts`, one for now; Cancel
  terminates the running one's worker, the next run gets a fresh one; on the main thread
  where there's no Worker) and `analysisCards` (the record's cards for the run); "Finding
  odds… 3s" with Cancel, "Waiting", runs survive moving between nodes; whole percents
  (`wholePercent`); the support and drafts lines from the turn player's decklist, the
  unnamed-prizes line from `Knowledge.ownDeck.unnamedPrizes`, both in TS; the opponent's
  turn on a player's record says "Analysis runs on your turns" with a jump to your nearest
  turn, and "End turn" analyses from the node before. `SHOW_SUPPORT` is gone: the support
  data loads the first time Analysis opens and reaches the board only while it's open.
  End to end through the WASM on the solver's tiny-deck game (fixture
  `solver-tiny-deck.json`): 13/28 → 46%, 0% and Already true, by hand
- ☑ [07 Goals kept in the Study](docs/tickets/m6/07-goals-in-the-study.md) · blocked by 03, 06.
  Done (2026-11-30): `Study.goals`, each a `StudyGoal` (node, the builder's rows as typed
  `GoalPart`s, horizon, optional note) in the Study code, session and import session; a code
  without goals still opens (still version 1), and a goal with a part or horizon it can't
  read whole makes the code refuse with a message, never half-read. Runs are no longer the
  goals: `useGoalRuns` keeps runs by goal id for the visit, started once when the goal's node
  is shown (moving away and back keeps the result), restarted by Edit; **Edit** reopens the
  builder on the stored rows, **Delete** asks only with a note, a goal note on its card
  (`NoteBox`); timeline goal markers, the log's goal icon (jumps there, opens Analysis
  without changing the remembered tab), "n more goals in this Study" jump links; the first
  tab is Analysis for a new game or goals at the start, else Log, then the remembered pick.
  Goals are set on the main line only
- ☑ [08 The line tree in Rust](docs/tickets/m6/08-line-tree-rust.md) · blocked by 05. Done
  (2026-12-01): `line_tree(…)` → `GoalAnswer` (`AlreadyTrue`, or the odds with a `LineTree`;
  WASM `line_tree`), `solver/src/solver/line.rs` (`docs/solver.md`, "The line tree"). Read
  off the search itself with every speed-up on: `best_command` / `best_picks` now return the
  option they found best, and the tree follows it, each odds the search's own value from the
  same table (exact along the tree even where order pruning left values low). Merged classes
  keep their first concrete command, answer or outcome (alike outcomes with the summed
  chance); a transposed position is expanded in place, so each step names its own line's
  cards. Shape: `Command` / `Choice` steps (odds, the command or picks, the record `nodes` it
  finished, next), `Chance` steps (outcomes likeliest first, each with chance, odds, nodes;
  the first 4 with a way to the goal carry their line, up to 20 listed, the rest summed in
  `others`, no-way ones in `noWay`) and `End { reached }` (the goal's check, or odds 0);
  `LineTree.record` is the record as the player knew it, cut at the node, so a line is that
  record plus its steps' nodes. `line_tree_from(…, moves)` (WASM too) expands a listed
  outcome on its own. Engine `Command`, `Pick` (TS `ChoicePick`) and `Outcome` now serialize.
  Tests: tiny and Lillie's decks, every outcome expanded, walked beside a session: each
  decision's option is the best of the legal ones by the plain search, each step's nodes are
  the session's, chances sum to 1 with the odds their average, every line passes `check` with
  its chance nodes `called` and ends with the goal's check from the board; real nodes of the
  mlucario-ceruledge import pass the same; seeded sampled play following the tree (its own
  sampler from what the player knew; alike cards off so outcomes match by print) agrees with
  the number on those real nodes and on the tiny-deck fixture (13/28)
  - Cost (release, mlucario-ceruledge, This turn): the tree adds the re-evaluation of each
    decision's options along the expanded lines, mostly table lookups. Node 28 "Solrock,
    Riolu": 2.8 ms, 229 positions alone; 3.0 ms, 279 positions with the tree. Node 44 "Mega
    Lucario ex, Riolu": 0.4 → 0.5 ms. Nodes 29 and 137 (odds 0): the same. On these decks'
    few supported cards the real trees are one line each (under 1 KB; the record they're
    written on is 6–26 KB); bushy trees come from draws and searches with real choices, as
    on the Lillie's test deck
- ☑ [09 The line tree on the Analysis tab](docs/tickets/m6/09-line-tree-ui.md) · blocked by 06, 08.
  Done (2026-12-01): runs call WASM `line_tree` and a result shows its tree
  (`replay/LineTreeView.tsx`, `replay/lineTree.ts`): an indented outline, a decision row per
  action in its log sentence with its thumbnail, chance rows ("Draw", "Your prizes", "Coin
  flip") with outcomes likeliest first ("… · 14% · then 100%"), the top 4 then "n more", the
  no-way ones as "Anything else · 54% · 0%", opened along the likeliest line, ending "Goal
  reached" or "Can't reach the goal"; unsupported cards marked. A row opens its line on its
  own record (as you knew it, cut at the node, the line after it) on the board, log and
  timeline ("Line: …" with **Back to the main line**, or Esc; "↳ If your prizes are … (14%)"
  in the log, a branch marker); the Study never changes. On a phone the sheet closes, and
  reopens with the same folding and scroll (kept by the page). Page tests
  (`Replay.line-tree.test.tsx`) answer the fake worker with the solver's own tree for the
  tiny-deck game. Not yet: outcomes past the top 4 have no line to click
  (`line_tree_from` is there for it)
- ☑ [10 Search speed-ups I: copies collapsed, order pruning, transposition tables](docs/tickets/m6/10-search-speed-ups-1.md)
  · blocked by 05. Done (2026-11-30): `odds_with(…, SpeedUps)` → `(GoalOdds, SearchStats)`,
  `SpeedUps::NONE` the plain search kept as the reference (`docs/solver.md`, "The numbers").
  Copies collapse by class (`solver/src/solver/key.rs`), order pruning by sleep sets
  (benching, attaching, evolving different Pokémon), a transposition table at the player's
  commands keyed by the table by print plus the history facts the rules read. Engine hot
  path, same behaviour: actions shared (`Arc<Action>`) between a record's nodes and a state's
  history, so cloning a session no longer copies every action (cloning was 80% of the time);
  your own deck after your first deck search read off the state instead of folding the record
  (300 µs a draw or search); `play_turns` without allocating. Tests: every oracle with the
  speed-ups on (and each alone on the tiny deck); equal keys give equal legal commands over
  seeded random lines through your turns of 6 real games and the tiny deck; plain and
  speed-ups agree on real mid-turn nodes (`solver/tests/solver_speed_ups.rs`: 404 node and
  goal pairs of two games in release within 20,000 positions, all 0 or 1 since few of these
  decks' cards have effects yet; odds strictly between come from the oracles). New:
  `odds_within(…, max_positions)` gives up with `SolveError::TooBig`
  - Found, fixed in 11 (2026-11-30): before your first deck search, a search's `Prizes`
    chance on a Live import with filled-in prizes panicked in `effect.rs` (its pool was Not
    seen yet, which counts the filled-in prizes; the deck it settles is from `unseen`, which
    doesn't). Its pool is now `unseen` less Known in your deck. And the solver searches
    `game::as_they_knew_it` (the record cut at the node, your prizes face down before your
    first deck search): with all six filled in, the record knew your deck's contents, so
    draws and the search had no chance at all (clairvoyance). The real-node tests now
    include nodes before your first deck search
  - Timing beside 05's (release, one core, same machine, the mlucario-ceruledge import):

    | Node | 05 | Plain now | Speed-ups |
    |---|---|---|---|
    | Turn 16 (Poké Pad) | 0.45 s, 8,546 positions (19k/s) | 0.12 s, 8,546 (70k/s) | 0.04 s, 890 positions, 554 looked up (22k/s) |
    | Turn 8 (Fighting Gong), "Mega Lucario ex" | not finished in 3 min | not finished in 5.5 min | **3.8 s**, 100,635 positions, 73,236 looked up (26k/s) |
    | Turn 4 (Ultra Ball, Meowth ex, Lillie's) | not finished in 25 min | — | not finished in 5 min |

    A position with the speed-ups costs about 40 µs, mostly its key (the history queries
    scan the whole history). Turn 4 is still out of reach: Lillie's Determination's 8-card
    draw has hundreds of thousands of outcomes, each searched to the end of the turn; that is
    ticket 11's (early exit, dominance), and maybe cards that act alike as one class
- ☑ [11 Search speed-ups II: hints order the search, dominance pruning, early exit](docs/tickets/m6/11-search-speed-ups-2.md)
  · blocked by 10. Done (2026-12-01): first the engine fix above (its own commit). Four more
  `SpeedUps`, each exact with its reason in the code (`docs/solver.md`, "Speed-ups II"):
  **alike cards** (`solver/key.rs`: blank Items, blank Supporters, and in the horizon's turn
  every Supporter once one is played, as one class each in keys, commands, picks and a
  chance's outcomes; only from your first deck search, since what you knew of your deck
  before it is kept per print), **early exit** (`solver/reach.rs`: in the horizon's turn, an
  In hand part with too few copies left or no card left that can bring one to the hand is
  impossible; other parts answer "possible"), **dominance pruning** (for a hand-only goal,
  with nothing left that shuffles the hand in: a command that only moves an unnamed card out
  of the hand with no effect is skipped), **hints** (commands that may bring cards to the
  hand first; order only). Tests: every oracle with all on and each alone; a small deck with
  Lillie's Determination, blank Items and Supporters (odds strictly between 0 and 1) and a
  Next turn case where a Supporter played this turn is live again next turn, plain vs all,
  all without hints, and each alone; the real-node test now includes nodes before your
  first deck search
  - Timing beside 10's (release, one core, same machine, mlucario-ceruledge, "Solrock,
    Riolu" unless named):

    | Node | 10's speed-ups | 11's speed-ups |
    |---|---|---|
    | Turn 16 (node 137), This turn | 0.04 s, 890 positions | **0.015 s**, 327 positions (plain: 0.12 s, 8,546) |
    | Turn 16 (node 137), Next turn | — | not finished in 5 min (> 2M positions, 17k/s) |
    | Turn 8 (node 89), "Mega Lucario ex" or the default | 3.8 s, 100,635 positions | **0.4 ms**, 1 position: no card left can bring one to the hand (odds 0) |
    | Turn 4 (node 44) | not finished in 5 min | not finished in 5 min (31k positions/s) |

    How far turn 4 is: its search reaches Lillie's Determination's 8-card draw from an empty
    hand, 386,488 outcomes, 69,028 with alike cards; each outcome takes about 740 positions
    to search to the end of the turn (Ultra Ball's discard pairs and Poké Pad's and Ultra
    Ball's picks dominate: about one choice per 4 positions), so about 50M positions (≈ 27
    min) per Lillie's draw, and the turn reaches that draw from many lines (Ultra Ball's
    discards and picks, Meowth ex before or after). It needs about 100× more: what to discard
    or which non-goal Pokémon to take merged by what the goal can still use (a provable
    "inert card" class), bounds that end a position's search below 1 (only 0 and 1 cut now),
    a transposition table at chance nodes (lines reaching the same Lillie's draw), and a key
    that doesn't rescan the history (about 10 µs a position). Else the sampled fallback in
    `docs/solver.md`
- ☑ [12 Goal part: In play / Active / Bench, Stadium in play, custom groups](docs/tickets/m6/12-goal-in-play.md) · blocked by 07.
  Done (2026-11-30): `Goal::InPlay { cards, at_least, place }` (`Place`: in play, Active,
  Bench) counts the top cards of your Pokémon there and, in play, the Stadium (whoever played
  it); attached cards don't count. The builder's In play row picks a card or group, N and
  **Where** (left out for Stadiums); **New group** opens the odds page's group editor (now
  shared, `components/GroupEditor.tsx`) and the goal's groups are saved with it
  (`StudyGoal.groups`), reopened by Edit and named in the goal's words. Tests: "Rare Candy in
  hand" Already true vs "Alakazam in play" 4/52 (and both together 0), an evolved Abra no
  longer counting as Abra, In play / Active / Bench / Stadium goals mixed with In hand by
  and / or against a tiny-deck brute force, the row and New group on the page, a goal with a
  custom group through Copy Study and back rerunning the same goal, and end to end through
  the WASM
- ☑ [13 Goal parts: Can attack, Energy attached](docs/tickets/m6/13-goal-can-attack-energy.md) · blocked by 06.
  Done (2026-11-30): `Goal::CanAttack { pokemon, attack }` and `Goal::EnergyAttached
  { pokemon, energy, at_least }`, Pokémon by their top card's name. Can attack runs the
  engine's own checks (`Session::attack_ready`: Asleep, Paralyzed, the cost), skipping only
  the going-first turn 1 rule and whether the engine can run the attack's text; Energy
  attached counts Basic Energy of the type, or every Energy card for Any. Both read only what
  the transposition key already covers. Builder rows start with a **Part** dropdown
  (`replay/GoalRows.tsx`); the Study keeps the parts. Tests: hand-made boards (going first on
  turn 1, Paralyzed / Asleep / Confused, a cost one short, a retreat into Makuhita that then
  attaches, a retreat that spends the Energy needed), Energy attached against a tiny-deck
  brute force, the rows on the page and end to end through the WASM
  - Not testable yet: "can't attack during your next turn" (no card has it in the engine;
    Riolu's and Mega Lucario ex's attacks with it are unsupported). Can attack follows the
    engine's attack check (`attack_ready`): the effect goes there when a card needs it
- ☑ [14 Next turn](docs/tickets/m6/14-next-turn.md) · blocked by 06. **Shelved** (owner,
  2026-12-01): too slow on real nodes; the builder hides it until it's taken up again (its
  open points: attacking this turn, "Already true", taking known prizes)
  Done (2026-12-01): `Horizon::NextTurn`: the search opens the session with the opponent as
  the passive opponent (their real board, draw then end turn) and plays this turn's commands
  with ending the turn as one of them, Checkup, their turn, your draw as a chance, then next
  turn up to the goal check, so this turn's plays are chosen before the draw is known. The
  transposition key already holds the global turn, so this turn's and next turn's positions
  never share a value. The engine now knocks out Pokémon at Checkup (damage at least printed
  HP), the opponent takes unseen prizes, the last prize wins, then promote or no Pokémon.
  Builder: **By when** This turn / Next turn, with "If your opponent does nothing on their
  turn" under it and on the result; the Study keeps the horizon; WASM `odds` takes it.
  Tests: a draw needed next turn (4/52), two Energy attachments, a bench-now-or-keep choice
  worth 4/52 and not the clairvoyant 7/52, a Poisoned Riolu Knocked Out (and with no Bench,
  lost), an opponent with a real deck playing nothing; engine Checkup Knock Outs; the page.
  Timing (`solver_timing`, release, `NEXT=1`): mlucario-ceruledge turn 16 (node 137), "Mega
  Lucario ex in hand", takes 42 ms and 890 positions by This turn, and doesn't finish in 5
  minutes by Next turn (turn 18, node 147, the same): every way to end this turn times each
  draw times next turn's search. Left for 11 and 17.
  - Narrow until M8 (marked in `docs/solver.md`): no attacking this turn; a game ended before
    the check fails the goal; taking prizes whose cards are known stops the engine, so your
    Prize cards for an opponent's Pokémon Knocked Out at Checkup end the run with an error.
- ☑ [15 Setup goals from node 0](docs/tickets/m6/15-setup-goals.md) · blocked by 04, 06, 10
  Done (2026-12-01): `Horizon::YourTurn1` / `YourTurn2` and `Going` (first, second) from
  node 0 of a new game or an import's setup nodes, against the passive opponent from the
  start; who goes first is the record's when it says (even at nodes before the choice), else
  the goal's, and a contradicting one is refused. The opening hand and mulligan redraws are
  chances with multiset outcomes; mulligans are averaged out exactly (only hands with a Basic,
  each over P(Basic)), so setup goals get a line tree like any goal (`line_tree_going`, WASM
  `line_tree` / `line_tree_from` with `going`). Exact setup speed-ups (`key.rs`): alike cards
  from the opening hand when nothing can go into the deck, and for a hand-only goal on a deck
  with no card files, every card the goal doesn't name as Basic Pokémon or not, with
  dominance in every turn. Builder at setup nodes: **By your turn 1 / 2** and, where the
  record doesn't say, **Going first / second**; the result reads "By your turn 2, going
  second"; the Study keeps `going`. Tests: a tiny deck against the closed form (turn 1 and 2,
  first and second, mulligans), Lillie's Determination going second beating going first,
  speed-ups against the plain search, an import's setup nodes following the record, three
  real lists with every card blanked equal to the odds page's `chance` to 9 digits through
  the WASM, the page. Assumptions, marked in `docs/solver.md`: the passive opponent never
  mulligans; both players draw on turn 1; a deck with no Basic has no odds.
  Timing (`solver_setup_timing`, release, one run): the Dragapult list (29678) blanked,
  "Dragapult ex in hand" by your turn 2 going second, 10 ms and 217 positions; as listed, it
  stopped at a 10M-position cap after 125 s (80k positions/s, unfinished): Lillie's
  Determination can shuffle into the deck, so alike cards stay off and the opening hand is
  1.3M sets of prints. Left for 20.
- ☑ [16 Solver in Web Workers, one per core](docs/tickets/m6/16-workers.md) · blocked by 06
  Done (2026-12-01): a goal runs on one worker per core (`navigator.hardwareConcurrency`, at
  most 8) with exactly one search's odds and line tree (`docs/solver.md`, "Many workers";
  `solver/split.rs`, WASM `split`, `solve_leaf`, `combine`). A worker walks the search a few
  steps deep into at least 8 subproblems a worker (the steps from the node and what sleeps
  there); the workers take them from a queue in order, each with a table of its own; a worker
  combines the answers by the search's own code (same tie order, same chance sums, same
  `others` / `noWay`). The combined walk also runs on partial answers (unanswered as NaN) and
  names the subproblems still needed, asked after each answer of exactly 1: workers on the
  rest stop, as the whole search stops at a sure line (turn 4's Lillie's lines are never
  opened). Answers cross as the JSON written (`float_roundtrip`). One goal at a time has the
  pool; Cancel stops all its workers and the next goal runs. Tests: split into 1, 8, 64 and
  1000 subproblems equals the whole search to the last bit (tree included) on the tiny-deck
  oracles, the Lillie's deck, setup goals going first and second and real mid-turn nodes, in
  any finishing order and solving only what's needed; all subproblems failing fails the
  answer; the runner with stand-in workers running the real WASM gives one worker's answer,
  a queued goal waits for the pool, Cancel stops all four and the next goal runs.
  - Many workers beside one (this PC, 20 threads, 8 workers; `solver_split` timing,
    release, and the WASM in Node `worker_threads`). From node 0 of a 60-card deck with 4
    Lillie's Determination, "Hariyama" by your turn 1 going second, 230 subproblems:

    | | one search | split, 1 worker | split, 8 workers |
    |---|---|---|---|
    | native | 8.9 s | 32.9 s | **4.6 s** (longest subproblem 1.7 s) |
    | WASM, Node workers | 6.8 s | — | **3.5 s** |

    The split costs about 3.7 times the work: each subproblem's table starts empty, so what
    the whole search looks up is searched again in each. On small nodes it's overhead only:
    node 28 "Solrock, Riolu" 3 ms alone, 20 ms on 8 workers (123 subproblems, opening the
    record for each). Left for 17 and 20: a table kept per worker across its subproblems, or
    no split for small searches; browser timings on the owner's desktop and phone (Analysis
    tab, a goal's "Finding odds…" seconds; `navigator.hardwareConcurrency` says the workers)
- ✗ **[owner + me]** [17 Performance budget](docs/tickets/m6/17-performance-budget.md) · blocked by 11, 15, 16, 34.
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): the expectimax it budgeted left the site; M6a's solver keeps the 10 s aim with a position cap and "Too big for now", no estimates.
  Decided early with the owner (2026-12-01), since turn 4 with Lillie's (~69k draw outcomes)
  was ~100× too slow natively: budget about 10 s a goal on the desktop, all workers; cards
  that can't matter to the goal as one class (19); then a position cap, past which big
  chance steps are sampled, seeded, shown "About 62% (±2)" (20). Browser timings on desktop
  and phone still to write down after 16 and 20
- ☑ [19 Cards that don't matter to the goal as one class](docs/tickets/m6/19-goal-relevant-classes.md) · blocked by 11.
  Done (2026-12-01): `SpeedUps::inert_cards` (`solver/inert.rs`, exactness argument there).
  For a hand-only goal in the horizon's turn, once nothing left can shuffle the hand into the
  deck (your Supporter played, or being played with no shuffle left), Energy, blank Items and
  Tools, Supporters, and Pokémon with no Ability in a card file (unless the decklist can put
  Pokémon into play or Rare Candy them) that the goal doesn't name are one class per search
  signature (which of the decklist's search filters they pass), in keys, picks and a draw's
  outcomes (enumerated by class straight from the class counts). It rests on the dominance
  argument: commands that only move such a card out of the hand are never needed; commands
  that put one into play still name its print. Never a Stadium, an Item with a card file, a
  Pokémon with an Ability (Meowth ex) or a goal card. Also: a transposition table at chance
  steps (the position's key, the chance, and what's left of the action, `Session::work_left`);
  early exit no longer counts copies in the discard pile or in play when nothing in the
  decklist can take them back; and an early-exit bug fixed (a search into the hand for a
  Pokémon with an Ability, like Meowth ex, can bring any card: it said "impossible"). Tests
  (plain vs classes, every oracle and the real nodes): a Lillie's deck after a first search
  (same odds, under half the positions), Meowth ex drawn by Lillie's, and Meowth ex discarded
  then taken back by Night Stretcher (which caught the early-exit bug)
  - Timing (release, one core, same machine as 11's; `BUDGET` in `solver_timing` stops a run
    past that many positions):

    | Node | 11's speed-ups | 19's speed-ups |
    |---|---|---|
    | Turn 16 (node 137), "Mega Lucario ex" | 0.015 s, 327 positions | **0.6 ms**, 1 position: the copies left are in the discard pile or in play, and nothing takes them back (odds 0; plain 0.12 s, 8,546) |
    | Turn 4 (node 44) | not finished in 5 min (31k positions/s) | not finished: 15M positions in 253 s (59k positions/s) |

    How far turn 4 is: a Lillie's Determination draw from it now has about 5,400 to 8,600
    outcomes by class (of 370k to 840k by print; 69k with 11's alike cards) and takes 35k to
    455k positions, 3 to 12 s (was ≈ 27 min). It still doesn't finish because the turn reaches
    Lillie's from many positions that really differ (which cards were discarded before it,
    so the deck it draws from): 69 different Lillie's draws in the first 5 minutes. Left for
    20's position cap and sampling; an exact speed-up would need bounds that end a position's
    search below 1 (only 0 and 1 cut now)
- ✗ [20 A position cap, then sampled big chance steps](docs/tickets/m6/20-position-cap-and-sampled-fallback.md) · blocked by 19, 16, 34
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): estimates are dropped (chances are exact under line rules); the position cap is redone in M6a.
  Built, budget not met (2026-12-01): turn 4 took 15.4 s at ±15 and the Dragapult setup gave no answer in 14 min, so the first acceptance criterion fails; open with the owner. A goal past the cap gets an estimate (`docs/solver.md`, "Estimates"); the page
  tries in positions, not seconds (`BUDGET`, `ESTIMATES` in `web/src/game/analysis.ts`): one
  exact search capped at 20,000 positions (small goals end there, with no split: ticket 16's
  first open point), then the exact search split, capped (100,000 a subproblem, 400,000 in
  all), then estimates: `Sampling { above: 64, samples: 48 }` capped (300,000 / 1,200,000),
  then `samples: 12` with no cap. An estimate searches each chance step with more than 64
  outcomes (by class) over that many drawn by their chance, a quarter as many under another
  sampled step, the rest exact; no clairvoyance (a draw is seen after its step). Seeded from
  the question, the turn and whose cards, each card's place fixed in advance per draw, so a
  position's estimate depends only on the position: split and one search give the same
  estimate to the last bit, and a decision's options see mostly the same cards (on the
  oracles the best-of leans under 2 points with 24 draws; independent draws leaned 8 to
  11). Margin from the draws' spread ("plus two"), carried up, 95% rounded up: "About 62%
  (±2)" on the Analysis tab, exact answers unchanged; the tree marks a sampled step
  (`samples`, each outcome's `count`: "Draw · 48 picked by their chance", "Riolu · 3 of 48
  · then 72%"). A worker keeps its transposition table across a goal's subproblems with the
  numbers its keys name prints by (ticket 16's second open point: answers stay identical;
  without the numbers, keys from another search meant other cards). Tables hold at most
  2^17 entries. Also fixed: order pruning in the setup (benching commutes only with an
  Active in play; with none, sleep sets skipped lines with the other Basic Active). Tests:
  over 100 seeds each on 12 oracle goals (Lillie's deck, setup going first and second, the
  tiny deck before its draw), the exact odds lie inside the margin about 94% of the time,
  each goal's average lean under 2.5 points; the same seed, the same estimate; split into
  1–1000 subproblems, the same estimate and tree; a sampled tree's lines pass `check`; the
  runner answers small goals without splitting, and past the caps estimates the same from 4
  workers as from 1; the page's wording. `GLOSSARY.md`: Estimate, Position cap;
  `docs/ux-guidelines.md`: "An estimate says so"
  - Timing (WASM in 8 Node `worker_threads` through the page's runner, this PC, one run
    each; `solver_timing` / `solver_setup_timing` with `JOB=path` write the question):

    | Goal | Answer | Time |
    |---|---|---|
    | Turn 4 (node 44), "Solrock, Riolu" | **About 58% (±15)**, 48 draws | **15.4 s**: first search 0.4 s, exact split past its cap at 2.5 s, the estimate 12.9 s (962k positions; its longest subproblem 12.7 s) |
    | Dragapult list (29678), "Dragapult ex" by your turn 2 going second | none in 14 min | first search and exact split past their caps at once (the opening hand, 1.3M sets of prints, is more than the cap: no split below it), 48 draws past a subproblem's cap at 16 s, 12 draws not finished after 14 min (8 workers' tables 1.8 GB) |

    On node 44 the estimate alone, an earlier run: 12 draws 1.9 s (±25), 48 draws 6.3 s
    (±15, 956k positions), 100 draws 13.9 s (±10, 1.5M); the longest subproblem sets the time.
    About 20,000 to 35,000 positions a second a worker in WASM. Open: margins this wide on a
    real turn (a 95% margin of ±2 needs about 2,400 draws of a step whose outcomes are 0 or
    1; stratifying a draw by the goal's cards would cut most of it); the setup with a real
    list stays far past the budget even estimated (each opening hand's turn 2 is a large
    search: sampling smaller steps too, `above` 16, didn't finish in 12 min either); one big
    subproblem holds up the rest (split it again when it hits its cap); a goal right at a cap
    may come out exact one run and estimated the next (a kept table makes a subproblem's
    count depend on what its worker did before); browser timings on the owner's desktop and
    phone (17)
- ☑ **[owner + me]** Grill (2026-12-02): node 26 of the Lucario sample ("Riolu", Lillie's
  drawing 8) went past the cap with 12,799 draw outcomes by class where the goal cares about
  a handful. One solver, made goal-aware: **outs** from the card files, chance steps counted
  over out classes by the closed form, exact only; a "Played this turn" goal part; thinning
  is ordinary commands by class, its worth shown by M7. `docs/solver.md`, "Outs and
  goal-aware chance steps"; `GLOSSARY.md`: Out, Thinning. Tickets 21–25 (`/to-tickets`)
- ☑ [21 Generic card words, with Fighting Gong and Lunatone](docs/tickets/m6/21-generic-card-words-gong-lunatone.md) · blocked by none.
  Done: `.of_type(t)`, `provided(in_play_named(name))`, a discard `.of(filter)`, and M4 11's
  `.only_one_per_turn_named` for "1 Lunar Cycle Ability each turn"; Fighting Gong (ASC-187)
  and Lunatone (ASC-105) as drafts. The solver stays exact with them: a Pokémon whose name an
  effect reads in play isn't skipped by dominance or inert, and a discard's filter splits
  inert classes (both found by tests against the plain search). Fighting Gong is offered at
  node 26 and finds Riolu, but the line tree there still opens with Lillie's: every estimate
  rates both 100% (they miss about 0.1% and 0.7% of the time), and the exact search is too
  big until 23, so that check is an ignored test for 23
- ☑ [22 Outs, worked out and shown in the result](docs/tickets/m6/22-outs.md) · blocked by 21.
  Done: `solver/src/solver/outs.rs`, `outs(cards, record, node, goal)` → `Outs` (named,
  search, recovery, draw; a search or recovery that finds an out is one too, so Meowth ex
  while a Supporter it can find draws; `needed` by an out), carried on `GoalAnswer::Odds.outs`; the result
  shows "Outs: …" by card name, "(unsupported)" marked. Node 26 "Riolu": Riolu, Ultra Ball,
  Poké Pad, Fighting Gong, Lillie's Determination, Lunatone; needed Basic Fighting Energy and
  Solrock (owner, 2026-12-02: Lillie's in, card names)
- ☑ [23 Goal-aware chance steps](docs/tickets/m6/23-goal-aware-chance-steps.md) · blocked by 22.
  Done as far as it goes: items 1b to 3 replaced by 33 and 34 (owner grill, 2026-12-03),
  item 4 is 29; node 44's timing criterion dropped for 34's owner review.
  Part (2026-12-02): `SpeedUps::out_classes` (live filters, harmless Items and Stadiums as
  inert) and search hints (goal cards first). Same odds on the oracles and the wide real-node
  run (6 games, 812 comparisons). Node 44's Lillie's draw: 49,791 outcomes by class → 6,329,
  searched in 1.4M positions (didn't finish in 4M before); node 44 still past 4M in all.
  Node 26: its Lillie's-first draw comes before any deck search, by print (1.58M outcomes),
  so it moved to exact deck knowledge as in 28 (owner, 2026-12-02). Node 44 still past 20M
  positions (10 min, release). Grill (2026-12-02): non-outs as one class isn't exact
  (thinning); thinning stays in, grouped by count. Next, first: capped chance groups, the
  ticket's own "counts capped" item, skipped on a wrong argument (one representative per
  group, accepted when its ceiling is 0 or it reaches the goal by a line reading only grouped
  cards; node 26's 65,885-outcome Prizes chance → 2; pitfalls in the ticket). Then by zone,
  measure node 44, then deck
  counts capped by the searches left, plus "goal holds after the draw" as one outcome and
  search cards nothing can reach dropping their filter (`docs/solver.md`, "Thinning grouped
  by count"). Short of ~10 s after that: bound pruning (29), never an inexact merge.
  Part (2026-12-03): capped chance groups for the `Prizes` chance (`SpeedUps::capped_groups`,
  `groups.rs`): a small Fighting Gong board 913 positions → under 12, the same odds as the
  plain search and the closed form; a sure line through a later draw splits its group; the wide real-node run (6 games, 812 comparisons, release, 32 min) the plain search's odds. Node 26
  with Fighting Gong played: 117,719 outcomes in 25 groups, the closed form's odds (its line
  tree still values every outcome: 25). Owner (2026-12-03): Prizes first, then draws to the
  hand; a later draw grouped alike and discards of untracked cards by count built later.
  Part (2026-12-03, 1a): draws to the hand by **line reuse** (`groups.rs`): each outcome
  tries the sure lines found at earlier ones through the engine's checks, worth 1 when one
  goes through, else searched. Lillie's test board 568 positions → 90, with Ultra Ball 6,564
  → 310, the plain search's odds; the 812 kept comparisons pass. Node 44 still past 20M
  positions (35 min). Owner grill (2026-12-03): next is a new ticket, sure-out groups by
  counts with closed-form chances, thinning before a shuffle as a pruning rule, more draws
  dominating; line reuse stays as its fallback
- ✗ [24 "Played this turn" goal part](docs/tickets/m6/24-goal-played-this-turn.md) · blocked by none
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): M6a starts with In hand only; recreated when the line rules take more goal kinds.
- ✗ [25 Grouped draws in the line tree](docs/tickets/m6/25-grouped-draws-in-the-line-tree.md) · blocked by 34 (rows by sure-out
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): M6a's line tree is built from draw groups, shown one line at a time with pickers.
  group, wording updated when it starts; owner, 2026-12-03)
- ☑ [26 Sturdy and faster tests](docs/tickets/m6/26-sturdy-and-faster-tests.md) · blocked by none; before 22 (owner, 2026-12-02).
  Test-only blank cards (`testing::BLANK_ITEM`, `BLANK_ITEM_2`, `BLANK_SUPPORTER`, set
  `TEST-`) replace Unfair Stamp, Judge and Crushing Hammer in the solver tests; the fast guard
  fails, naming the card, if a card file claims a `TEST-` print or a real card the solver
  tests still use as blank (`testing::USED_AS_BLANK`: Kadabra, Alakazam, Hariyama, Solrock,
  Riolu, Mega Lucario ex, Risky Ruins); the card-file skill greps the tests first. Seeds:
  over seeds 0–4, 7, 10 the estimate test has exactly one sampled step per case (now asserted
  per case), keys meets 2,579–2,707 positions again (> 2000), the split setup test and the
  no-Basic mulligans don't move (18, 331); the other counts have no seed (called boards).
  `[profile.test] opt-level = 3`, and `solver_split`'s late node moved from 137 (about 200 s
  optimized) to 148 (75 ms). Whole `cargo test`, Windows dev PC, crate touched: **2,679 s
  before** (solver_split 2,220 s), **76 s after** (14 s compile, unit tests 41 s); a clean
  compile is 53 s instead of 24 s. Not worth cargo-nextest: no binary but the unit tests
  takes more than 5 s
- ✗ [27 Test-only blank Pokémon](docs/tickets/m6/27-test-only-blank-pokemon.md) · blocked by 26; no rush, the guard covers it until one of the seven gets a card file (owner, 2026-12-02)
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): only the expectimax's tests needed it; recreated if a line-rule test does.
- ☑ **[owner + me]** Grill (2026-12-02) on skipping lines known to be worse: a position's
  **ceiling** (the goal can't beat its cards being out of the prizes, nor the Energy cap
  from the decklist) stops a decision once a command reaches it: Fighting Gong at node 26,
  without trying Lillie's. Bound pruning deferred until measured. `docs/solver.md`,
  "Search"; tickets 28 (rewritten) and 29
- ☑ [28 Ceiling stop](docs/tickets/m6/28-ceiling-stop.md) · before 23; node 26 moved to exact
  deck knowledge (below, owner 2026-12-02). `solver/src/solver/ceiling.rs`: every part's
  ceiling by hand (In hand, In play with the place's room, Can attack and Energy attached
  with the Energy cap, And / Or jointly, 0 or 1 once the prizes are known); `SpeedUps::ceiling`
  on in `ALL`. Turning it on everywhere found the plain search rating a line above a true
  ceiling: before the first deck search, once seen cards go back into the deck (Lillie's
  Determination), `own_deck`'s lower bound forgets which copy was drawn ("it may have been
  the known one"), so later draws are too hopeful (2/7 for a Makuhita instead of 1/9; test
  `after_lillies_shuffles_seen_cards_back_the_ceiling_stop_keeps_the_odds`). So before the
  first search there's no ceiling while a card of the player's went into the deck since the
  setup, or one they may still use this turn can put cards into it. The wide real-node run
  (6 games, 800 comparisons, release, 18 min): the same odds as the plain search. Timings
  (release, Windows dev PC, capped at 2M positions, neither finishes either way): node 44
  "Solrock, Riolu" 52.9 s with it, 49.9 s without; node 26 (index 25) "Riolu" 62.4 s with,
  54.8 s without: about 940k ceilings at about 5 µs each (4.8 s), the rest a different mix
  of positions. Not done: the hint that tries a search for a goal card before a draw (only
  the order; nothing to measure it on until node 26 gets a ceiling)
- ☑ **[owner + me]** Grill (2026-12-02): exact deck knowledge after seen cards go back into
  the deck (`docs/engine.md` "Exact after seen cards go back in", `docs/solver.md` "Ceiling
  stop"). Weighted prize splits, reweighed by each draw's prints (never which copy), in
  place of the M6 01 lower bound for the engine's chances; the board's lists unchanged; the
  ceiling uses the same weights and its guard before the first search goes; a search for a
  goal card tried before a draw (the hint ticket 28 left open). Redeemable Ticket (moves
  prizes unseen) out of scope, its own ticket when supported. No glossary terms
- ☑ [30 Exact draws after seen cards go back into the deck](docs/tickets/m6/30-exact-draws-after-seen-cards-go-back.md)
  · blocked by none. `game::knowledge::PrizeWeights` from the knowledge walk (per print seen
  going back in: n choose k when it went in, times n − k per draw of it, times k and shifted
  per prize of it taken and seen); `UnknownDeck { prizes, weights }`, the pool the deck and
  prizes together, odds a product over prints; the first search's `Prizes` chance weighted
  once a print is listed; position keys hold the weights. Checked against a brute-force deal
  (`engine/exact_draws.rs`: with and without shuffle-backs, a prize taken, the 6/88
  example); the old lower-bound test now exact by hand; the ceiling test's last card 1/9 by
  brute force (the lower bound said 2/7)
- ☑ [31 The ceiling with the weights](docs/tickets/m6/31-ceiling-with-the-weights.md)
  · blocked by 30. The ceiling weighs each prize split by the engine's weights (a class's
  weight the product of its prints'); the guard before the first search is gone. Pool and
  weights from the knowledge walk once any card went into a deck since the setup (a card
  put into the pool loses its id, so the old "of the player's" check never matched), else
  from the state as before. By hand on the Lillie's board: after the shuffle-back and 8
  draws, Makuhita 1/9, Riolu 1/18, either 1/6 (pairs weighted by ways × the last card's
  copies, 54 in all); 3/28 on turn 4 with Lillie's in hand. On/off on small decks (owner,
  2026-12-02): no real node or real-decklist board with a choice finishes yet, as the
  weighted `Prizes` chance has no classes; that test moved to 32. Found on the Run Away
  Draw board: dominance pruning skipped benching a Basic with no Ability, which is what's
  promoted when Run Away Draw takes the last other Pokémon (0.8009 vs 0.8145); it now stays
  in while a card can take a Pokémon out of play. The split-estimate test's "Riolu and Poké Pad" is now an exact 0 (the
  ceiling's early exit, on with Lillie's in hand), no longer an estimate
- ✗ [32 Try a search for a goal card before a draw; node 26 exact](docs/tickets/m6/32-search-before-draw-node-26-exact.md)
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): an expectimax speed-up; M6a's "search for what's missing" line rule covers it.
  · blocked by 31
- ☑ [35 Cheap tests for speed-up rules](docs/tickets/m6/35-cheap-tests-for-speed-up-rules.md)
  · blocked by none; before 33 (owner, 2026-12-03: an hour of tests per rule doesn't scale).
  Small boards (`solver/src/solver/tests/small_boards.rs`): 7 boards, 15 goals (Lillie's after Fighting
  Gong, with Ultra Ball, Lunar Cycle, playable blank Items, the `Prizes` chance, the tiny
  deck, the kit), the plain search's odds kept in `small-boards-reference.json` (rewrite:
  about 1m45 in release, the slowest goal 105 s; two goals of 10 and 17 min dropped).
  `SpeedUps::each_alone` / `each_left_out` read the struct's fields (serde), so the tiny
  deck's "each alone", the inert tests, the small boards and the wide run's 812 kept
  comparisons cover a new flag at once; the kept checks run every speed-up and each left
  out side by side (wide: 11.6 s, small boards: seconds). `rule_test(board, goal,
  without)`; capped groups' Lillie's and Ultra Ball tests rewritten with it. Test-only kit
  with card files (`cards/test_only/`, `TEST-4`…`TEST-7`): Hand Size Supporter
  (`draw_until(6)`), Draw 4 Supporter, Damage Item (`more_damage_this_turn(30)`, applied at
  step 2 of the damage order, only to an attack that does damage; owner chose real words,
  2026-12-03) and Unclassified Item (`unclassified()`, no real card file may use it). The
  solver counts `draw_until` as reading the hand's size (dominance and inert wait, as for a
  shuffle-in); the damage-only Item isn't harmless until 33
- ☑ [33 Thin before the shuffle, more draws dominate, a second Ability copy isn't an out](docs/tickets/m6/33-thin-before-the-shuffle.md)
  · blocked by 35 (owner grill, 2026-12-03; `docs/solver.md`, "Sure-out groups and the
  rules before a draw", steps 1 to 3). Built: `SpeedUps::ability_copies` (`outs.rs`; at node
  26 Lunatone is no longer an out, nor its Energy and Solrock needed), `thin_before_shuffle`
  and `more_draws` (`solver/thin.rs`), harmless by effect (`inert::harmless_effect`: the
  Damage Item is inert after the Supporter, the Unclassified Item isn't). Added to the spec's
  argument: no specific discard filter, and Bench room for benching. Two small boards added
  ("Lillie's or Draw 4 in hand", "Meowth ex picks Lillie's or Draw 4"; 17 kept goals); the
  second found early exit and the ceiling missing a search for a drawing card (0 for 0.945),
  fixed in `reach.rs`. The inert test now measures with thinning off on both sides, and one
  split goal has 5 subproblems (fewer first commands). Owner review (2026-12-03): "needed"
  also counts what an Ability in play still to use needs (node 26: Basic Fighting Energy for
  the Lunatone on the Bench), and never a name already in play (Solrock)
- ✗ [34 Sure-out groups, then the later draw](docs/tickets/m6/34-sure-out-groups.md) · paused
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): the rest was expectimax work; its sure-out groups, closed-form chances and Ultra Ball's cost by count carry into M6a's draw groups.
  (owner, 2026-12-03) for a design change: a goal-directed planner in place of the expectimax
  with speed-ups, to be settled in `/grill-with-docs` (the ticket's last section is the brief).
  Built: sure-out groups for the player's draw (Lillie's board: 64 positions against 343, the
  plain search's and the hand-computed odds) and Ultra Ball's cost by count. Owner calls: no
  falling back to hands; a covered group's line built from the matching, a refused step an
  error; criterion 3 dropped; recoveries as sure outs later
- ✗ [29 Bound pruning (only when measured)](docs/tickets/m6/29-bound-pruning.md) · blocked by 28, 34
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): an expectimax speed-up, no longer pursued.
- ☑ Owner calls (2026-12-01) to build:
  - ☑ Hide Next turn. Done: the builder has no "By when" choice; a stored Next turn goal
    still opens, shows and edits as Next turn (solver, codec and runs untouched)
  - ☑ Start over asks first during an import in progress. Done: same confirm dialog, "This
    closes the import. Your answers so far will be lost." (the old wording didn't fit)
  - ☑ After Change answers, a note (and a goal) moves to the node of the same action, and
    when one can't, finishing the questions warns that it deletes it. Done: Change answers
    saves each one's anchor (turn, the action's content without its changes, its position in
    the turn); finishing finds the same turn and content at the same position, else the same
    one among that turn's identical actions (`replay/reanchor.ts`). The last question step
    shows "Finishing will delete 2 notes: ..." from the rebuilt record so far
- Owner calls (2026-12-01): a game that ends before the goal's check is not reached;
  Energy attached of a type counts Basic Energy only (Special Energy provides nothing yet);
  Can attack counts an attack whose text isn't supported yet; the shuffle-back
  approximation of Not seen yet stays (ticket 01's rule).
- ☑ Owner call (2026-12-01) to build: when a card asks the passive opponent to choose
  during your turn, the solver treats each of their options as a chance outcome, equally
  likely (today it stops with an error). Done: every answer to an opponent's choice is an
  equally likely outcome (`their_answers`); the line tree shows it as a chance step
  (`ChanceStep::OpponentsChoice`, "Your opponent's choice (each as likely)", "If your
  opponent chooses Riolu (50%)"), each branch naming the cards picked by print with the
  answer in `picks`. No supported card asks the opponent to choose yet, so the test uses the
  engine's one such choice: their promote after a Knock Out at Checkup, by Next turn (with
  your prizes already taken, since taking your own known prizes waits for M8)
- ✗ **[owner]** [18 Review](docs/tickets/m6/18-review.md) · blocked by 02–25
  **Cancelled** (owner grill, 2026-12-03; ADR 0004): it would review the solver being replaced; M6a has its own review.
- Later: short share links for Studies (a code in the URL, Workers + KV)

## M6a — Solver: line rules and draw groups ☐
Spec: `docs/solver.md`, "Line rules and draw groups" and "The line tree";
[ADR 0004](docs/adr/0004-line-rules-not-exhaustive-search.md). Line rules propose the lines,
the engine checks every step, draw groups value each chance step by the closed form. A line's
odds are exact and never over-claimed; a line no rule proposes is a missed line, found by
feedback and the tests. Starts with In hand, this turn; more goal kinds later.
- ☑ **[owner + me]** Grill (2026-12-03, from ticket 34's last section): the contract (sound,
  not complete), line rules generic by effect (candidate lines, options compared, never every
  combination), draw groups keyed by what the rules read (no fallback to hands, no line
  reuse, a refused step an error), the expectimax kept as the tests' reference (never run
  automatically past a minute; a bigger run with the owner's OK and a time estimate),
  missed lines (reported, known), JSON feedback to copy, the line tree one line at a time
  with pickers. `docs/solver.md`, ADR 0004, `GLOSSARY.md` (line rule, draw group, missed line;
  line reuse, hint policy, estimate removed), `docs/ux-guidelines.md`
- ☑ **[owner + me]** `/to-tickets` for M6a (2026-12-03): tickets 01–10 in
  `docs/tickets/m6a/`. Owner calls: the solver item split into 03–05; 01 keeps the reference
  search on the site until 03 and drops the split and estimates from the crate too; before
  09, a node before the first deck search reads "Not available yet"
- ☑ [01 The site runs one search per goal, In hand / This turn only](docs/tickets/m6a/01-one-search-per-goal.md)
  · built (2026-12-03): the builder offers In hand only; a stored Next turn / In play / Can
  attack / Energy attached goal opens "Not available yet" and runs nothing (setup horizons
  stay, In hand only); one worker a goal (`createAnalysisRunner`, `POSITION_CAP` 250,000, the
  WASM `line_tree` takes the cap and returns an `Attempt`); "Too big for now" past it; `split`,
  `Sampling`, `Est`, `margin`, `samples`, `count`, `aboutPercent` and the split tests are gone
  from the crate and the page. The reference search stays, now exact only.
- ☑ [02 Know a better line?](docs/tickets/m6a/02-know-a-better-line.md)
  · built (2026-12-03): the button, box and Copy on every answer, "Already true here" and "Too
  big for now" (not "Not available yet"); `web/src/replay/feedback.ts` writes the JSON;
  `notConsidered` is empty until 03.
- ☑ [03 Line rules with no draw: search for what's missing](docs/tickets/m6a/03-line-rules-no-draw.md)
  · built (2026-12-03): `solver/src/solver/rules.rs` (rules 1, 2 and 6, one line, no chance
  step), the WASM `line_tree` runs it; `Attempt::BeforeFirstSearch` ("Not available yet:
  before your first deck search", every setup goal too); `SolveError::Refused` names the card
  and the step; `GoalAnswer.notConsidered`, shown as "Not considered" and in the feedback
  JSON; "Best line porytools found" under the number. Equal to the reference search on 8
  no-draw boards, never above any kept small board. Web tests on a new fixture after a first
  search (`solver-after-first-search.json`); the line tree's UI tests read the reference's
  kept tree until 07 (now `solver-options-answer.json`, the line rules').
  Owner call (2026-12-03): rule 6's discards spare only what the line no longer needs (not
  every out), and one search takes every copy a part is short (test kit: Search 2 Item).
- ☑ [04 Shuffle-and-draw Supporter, split into draw groups](docs/tickets/m6a/04-shuffle-and-draw-groups.md)
  · built (2026-12-03): rules 3, 4 and 7 in `rules.rs` (`docs/solver.md`, "Built (M6a 04)",
  with why a draw group's value is exact for the line). The line is a tree: the draw splits
  into the M6 34 groups, the rules run again on each group's example hand. Before the
  shuffle: the searches' line when it reaches, else harmless plays, each search Item played
  first or kept (both valued, the better kept), then the Supporter that draws the most; with
  none in hand, a search that finds one (Meowth ex). Rule 2's preference now reads the
  decklist and the print, never the deck or the hand's order. Judge's card file
  (`.each_player()` on the shuffle and the draw; Team Rocket's Petrel is the unsupported
  Supporter in `unsupported.rs` now). Owner calls (2026-12-03): node 26 is before the first
  deck search, so it moved to 09 (the kept small boards with a shuffle-and-draw Supporter
  after a first search are the reference here, all equal); Judge written in this ticket.
  Missed line: "kit cards", whose best line plays the draw-until-6 Supporter. With Judge
  playable the wide run's kept odds for mlucario-ceruledge are stale (node 95 "Mega Lucario
  ex" 0 → 0.509): skipped by the kept-nodes test (`STALE` in `solver_speed_ups.rs`) until the
  rerun below
- ☑ Rule 7 as options (owner, 2026-12-03): each shuffle-and-draw Supporter in the hand, and
  each one a search can pick, is played and valued by its own draw groups, the best kept
  (Lillie's Determination for every In hand goal). Every option reaches the tree since 07 (Judge with its odds beside Lillie's)
- ☐ Rerun the wide run's stale games at M6a's end (owner, 2026-12-03: more of the Lucario
  game's cards are coming first). `STALE` is gone (08): each game keeps a fingerprint of the
  card files its record uses, and `print_the_stale_games` names the stale ones with the
  command that reruns just them (`GAME=…`), by hand, never automatically (owner,
  2026-12-04). mlucario-ceruledge is stale since Judge
- ☑ [05 A drawing Ability after the draw (Lunar Cycle)](docs/tickets/m6a/05-drawing-ability-after-the-draw.md)
  · built (2026-12-04): rule 5 in `rules.rs` (`docs/solver.md`, "Built (M6a 05)"), by effect:
  each usable plain-draw Ability in play, and a Basic in the hand with one (benched first), is
  an option beside rule 2's next search, all valued by their draw groups, the best kept;
  draws chain to any depth. The exactness argument is rewritten for any number of draws
  after a group, with a check at every later draw (`SolveError::NotExact`). The test-only
  Draw 2 Pokémon (`cards/test_only/`). Owner call (2026-12-04): a Live import's unnamed
  prizes count as in the deck for the line rules too, so node 44 (4 of 6 prizes named)
  answers: "before your first deck search" now reads `has_seen_deck`. Node 44, "Solrock and
  Riolu in hand": the owner's line, 88.55%, 30,782 positions, 1.3 s native and WASM (about
  24k positions a second: the site's 250,000 cap is about 10 s, unchanged). Its table
  (`rules_table`): `cargo test --release --test solver_line_rules -- --ignored --nocapture`.
  Missed line: a drawing Ability before the Supporter's shuffle (out of scope here): Draw 4
  Supporter with a Basic Fighting Energy in hand, Lunar Cycle first 76.5% vs 73.2%
  - ☑ Weak spots (owner, 2026-12-04): two drawing Abilities competing for one Energy, the
    better order kept by value (test-only Energy Draw 2 Pokémon; fails with the comparison
    off); the draw/search order rules (draw first when the search finds every card still
    short, search first when another has no search, a thin when the search finds nothing that
    helps), each a small board equal to the reference search and a closed form; node 44 the
    same odds, 29,486 positions. Skipped for now (owner): a test of `SolveError::NotExact`'s
    error path (no real or test-only card reaches it; testing it needs the check pulled out
    as a function, a new seam)
- ☑ **[owner + me]** [06 Node 44's table reviewed](docs/tickets/m6a/06-node-44-table-review.md)
  · reviewed (2026-12-04): no disagreements. 88.55%; the line, the options (Lillie's over
  Judge, Ultra Ball played before the shuffle 88.55% over kept 87.16%) and the groups
  (covered 73.78%; one useful card and an Energy, Lunar Cycle, 70.41%; none, 28.14%; no way
  2.41%) accepted. Two printout notes went to 07 (a step with nothing to choose, a nested
  option's parent). Owner: "Riolu and Solrock in play" is the more realistic question;
  Basics in play is the next goal kind to bring to the line rules (searches before the
  shuffle become progress, Bench room a limit), a ticket after a grill
- ☑ [07 The line tree from the solver: options and draw groups as pickers](docs/tickets/m6a/07-line-tree-pickers.md)
  · built (2026-12-04): `LineStep::Options` (every option a rule valued, with what it plays,
  its odds and its line, the best first) and each draw group named by its outs (`GroupCards`;
  `docs/solver.md`, "Built (M6a 07)"). The page shows one line: action rows in log sentences,
  native-select pickers for options and groups ("For example: …" under a group), "No way to
  the goal" ending the line; the default line is the best option and the likeliest group that
  can reach; a pick rewrites the rows below at once, kept by the page; a row opens the line as
  picked on the board. The owner's table is read off the tree (options at every level, a
  nested one naming its parent, a forced discard printed). Node 26 is before the first deck
  search (moved to 09), so node 44 is the seam: its options as reviewed in 06. Web tests on
  `solver-options-board.json` / `solver-options-answer.json` (Lillie's or Judge, each draw's
  groups); the reference tree fixture is gone. Wording call to check (owner): "No outs" names a
  group that drew no outs and can still reach (Lunar Cycle); the groups worth 0 are "No way to
  the goal"
  - ☑ Owner's desktop review (2026-12-04): a draw's picker after the play that causes it;
    "With your choices: n%" under the best line's number; "Your play" pickers (solid, accent)
    told apart from "If you draw" pickers (dashed, muted); outs, Not considered and card
    support each one collapsed line. Rules added to `docs/ux-guidelines.md`
  - ☑ Owner's review, second pass (2026-12-04): what Meowth ex takes picked after its
    Ability's row; "No way to the goal" kept; a draw's groups named by their outs and shown as
    one entry when the outs and odds match, "Riolu or Solrock" when they differ by one goal
    card (node 44's Lillie's draw: 158 groups → 6 entries; the tree 3.5 MB → 90 KB). This
    reverses the M6 ruling (2026-12-02) that rows are never merged for display
  - ☑ Owner's review, third pass (2026-12-04): "Report issue" (was "Know a better line?"),
    set apart; goal list bullets by the first line; goal markers centred on their node; a
    play choice grouped with the plays made only because it is picked (`LineOption.steps`);
    an example hand's named cards in a muted orange (`ChanceBranch.named`). Accepted by the
    owner: ticket done
- ☐ Draw groups: a search classed by the goal parts it finds when the rules are sure to spend
  it on one (owner question, 2026-12-04: why Poké Pad and Fighting Gong split node 44's
  Lunar Cycle groups). Today a group that isn't covered keys every tracked class exactly, so
  searches with different extra finds (Fighting Gong an Energy, Poké Pad a Lunatone) are
  apart, though the order rules spend each on a goal card. Needs its exactness argument and
  a check, tests against the reference search, and the positions before and after (fewer
  groups to solve, not just to show). Ticket to write
- ☑ [08 The missed-lines list](docs/tickets/m6a/08-missed-lines-list.md) · blocked by 05.
  `solver/tests/fixtures/missed-lines.json` (`solver::missed_lines`), checked by the small
  boards' test and the real nodes' (`solver_missed_lines.rs`, 1.4 s for the kept
  comparisons): nothing above the kept odds; 42 missed lines listed, the "kit cards" board's
  2 and 40 on 16 nodes of the five current Alakazam games, all at 0 where the reference
  finds a line. Rewritten with `PORYTOOLS_REWRITE=1`, keeping reports added by hand and the
  owner's state and notes. Added at the owner's ask (2026-12-04), to spend less time
  checking each change: the wide run split by game with stale games found by card-file
  fingerprints (above), and the review sheet for draft cards (`npm run review-sheet`)
- ☑ [09 Unknown prizes: draws and the Prizes chance grouped by outs](docs/tickets/m6a/09-unknown-prizes.md)
  · built (2026-12-04): every node of the turn answers before the first deck search too
  (`docs/solver.md`, "Built (M6a 09)", with its exactness argument). A draw from the unknown
  deck and the first search's `Prizes` chance split into groups by every tracked class's exact
  count, with the engine's prize weights once seen cards went back in (a print seen going in
  is tracked; a group's chance a coefficient of a product of polynomials); a `Prizes` group is
  named by the goal cards it leaves in the deck, and the page reads "If your deck still has
  Riolu · 99% → 100%", no "For example". Found on the way: each `Prizes` group now answers the
  search's choices for the play as it was (the tiny deck took Riolu where Ultra Ball was
  played for Mega Lucario ex); the searches' line is an option beside the Supporters when it
  reaches only sometimes, and taken when it reaches the ceiling; a group whose ceiling is 0
  isn't played out; a later draw whose classes would split an earlier draw's harmless cards
  is built without classes. Owner call (2026-12-04): setup goals (By your turn 1 / 2) read
  "Not available yet" and run nothing until the line rules cover the setup, so
  `Attempt::BeforeFirstSearch` and "Not available yet: before your first deck search" are
  gone. Node 26, "Riolu in hand": 99.91%, the closed form 1 − C(49, 3) / C(52, 6) (the
  ceiling), 4,809 positions, 0.08 s native. Tests: `unknown_prizes.rs` (closed forms; the
  reference search on boards with a draw before the first search, even and uneven weights),
  node 26 in `solver_line_rules.rs`, the kept small boards before the first search (now
  checked: never above), the page through WASM (`Replay.before-first-search-wasm.test.tsx`).
  Missed line listed: "Lunar Cycle after Fighting Gong", "Hariyama" (66.1% vs 75.4%), a thin
  before Lunar Cycle with Fighting Gong taking a second Basic Fighting Energy (rule 5's thin
  skips a search that finds a needed card)
- ☑ [11 A drawing effect before the Supporter's shuffle](docs/tickets/m6a/11-draw-before-the-shuffle.md)
  · built (2026-12-04; `docs/solver.md`, "Built (M6a 11)", with its exactness argument). The
  missed line of 05 is fixed: before a shuffle-and-draw Supporter each usable drawing Ability
  is used now or kept for after its draw ("Use Lunar Cycle after the Supporter",
  `OptionPlay::KeepAbility`), both valued; in each of its groups the rules apply again, so a
  group that reaches plays no harmless card. Groups before a shuffle count the playable
  harmless cards by class up to their limits (Energy, Basics, Tools, a Stadium, Items); a
  Supporter that can't be played, or that draws no more than one in the hand and does nothing
  else, is harmless (Judge stays an out: owner, 2026-12-04, its shuffle of the opponent's hand
  makes it an option of its own). A
  table of draw values (keyed by `key.rs` with the draw's harmless cards merged) and of rule
  2's lines; a branch answered from the table gets its line once the best line is chosen
  (`Rules::expand`), so the page needs no change. A Switch's Benched choice answered (it was
  refused at node 44). The Draw 4 board: 76.50% / 19.25%, equal to the reference. Node 44
  with a Basic Fighting Energy in hand (test-only copy): 92.28%, 137,199 positions, 5.6 s
  native (was 1.35 M positions, 98 s); node 44 itself 88.55% in 7,442 positions (was 29,486).
  Missed line found (not on a kept board, so not in the list): once Lunar Cycle is used, a
  drawn Basic Fighting Energy could be attached before the shuffle, but its discard filter
  keeps it tracked all turn (76.10% vs the reference's 76.48%). Fixing it means a filter
  whose effect is spent reads nothing, a rule of its own (ticket 13)
- ☑ [12 A thin may take a needed card the hand already holds enough of](docs/tickets/m6a/12-thin-past-needed-cards.md)
  · built (2026-12-04; `docs/solver.md`, "Built (M6a 12)"). Rule 5's thin counts a needed
  card as useful only while the hand is short of it: an out in the deck needs it, or the hand
  holds fewer copies than the uses left this turn (Abilities in play not yet used, drawing
  Basics in the hand rule 5 could bench; limited by name counted once). "Lunar Cycle after
  Fighting Gong", "Hariyama": 66.1% → the reference's 75.4%, gone from `missed-lines.json`;
  the thin's `Prizes` chance now keeps apart each print its search can take (Lunatone had
  been merged as harmless). Node 67, "Unfair Stamp": 33.72% → 34.09% (Fighting Gong thins
  too); nodes 44 and 26 unchanged. Missed line found (not on a kept board): no rule searches
  for a card a drawing Ability needs (that board with no Energy in hand: 0% vs 65.4%)
- ☑ **[owner + me]** Outs are ways with requirements (owner grill and `/to-tickets`,
  2026-12-04, [ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md), `docs/solver.md`
  "Outs"): tickets 14–17; replaces ticket 13, whose seams carry over to 15
- ☑ [14 Requirement cards are outs](docs/tickets/m6a/14-requirement-cards-are-outs.md)
  · blocked by none (a prefactor: no odds change). Done (2026-12-04): `OutKind::Requirement`
  (`outs.rs`, read by DSL word in `requires`: a discard with a filter, a condition on a name
  in play; a discard by count requires none), `Outs::kind_of`; `Outs.needed` gone, and the
  draw groups, sure outs, rule 2's order, rule 5's thin and the spare cards read the
  requirement outs instead. Every odds test unchanged (nodes 44, 26, 67 and the reference
  checks). Tests: the Energy Lunar Cycle discards is an out until it is used, Ultra Ball's
  cost by count makes none, node 26's outs (`solver_outs.rs`), and the page's outs line
  (`Replay.outs.test.tsx`, fixtures `solver-lunar-cycle-*.json`)
- ☑ [15 Spent outs stop tracking cards](docs/tickets/m6a/15-spent-outs-stop-tracking.md)
  · built (2026-12-04; `docs/solver.md`, "Built (M6a 15)"). `outs::required`: what the outs
  not spent require, read from the position (an Ability used or being used, the turn's
  Supporter played or being played, no copy where it could still be used, a Basic with the
  Bench full), feeds `Thin::unread`/`harmless_play` and the draw groups instead of the
  decklist's discard filters and in-play names. The Lunar Cycle board with Blank Supporters
  and 3 Fighting Energy in the deck, "Riolu in hand": 76.10% → the reference's 76.48%. Nodes
  44, 26, 67 keep their odds with fewer positions; node 44 with the Energy in hand 92.28% →
  92.65% (76,451 positions, was 137,199). Test-only Energy Draw 3 Supporter (TEST-11). Found:
  **missed line**, a requirement card played as a thin before a hand shuffle ("2 Riolu" on
  that board 16.14% vs 17.20%; owner to decide whether it gets a ticket); **error** (there
  before), a second draw before the shuffle splits Energy the first counted as playable
  (`NotExact`, Energy Draw 2 after Lunar Cycle with Psychic Energy in the deck)
- ☑ [16 Rule 2 searches for any kind of out](docs/tickets/m6a/16-rule-2-searches-for-any-kind-of-out.md)
  · built (2026-12-04; `docs/solver.md`, "Built (M6a 16)"). Past goal cards, rule 2 offers the
  preferred search for each kind of out in the deck (an out that searches, a recovery, a draw,
  a requirement card the hand doesn't cover), each valued, at the command and at the search's
  choice; with a drawing Ability usable they join it as options. "Lunar Cycle after Fighting
  Gong" with no Energy in hand, "Hariyama": 0% → the reference's 65.42%. Node 67, "Unfair
  Stamp": 34.09% → 35.66%; nodes 44 and 26 unchanged; missed-lines list unchanged
- ☑ [17 The page lists the outs in play and in the hand](docs/tickets/m6a/17-page-lists-outs-in-play-and-hand.md)
  · built (2026-12-04; `docs/solver.md`, "Outs", the page's outs list). `Out.place` (deck,
  hand, play) and `Out.ability`; `outs::listed_outs` adds the hand's outs and the Abilities in
  play not spent to a result (the rules still read the deck's), goal cards in the hand
  included. The outs line opens to one list, each card named once ("Riolu, Basic Fighting
  Energy, Lunar Cycle (Lunatone)"; owner, 2026-12-04: no groups by place); the feedback keeps
  where each is. Node 44: Lunar Cycle (Lunatone), Ultra Ball and Meowth ex in the hand; gone
  after Lunar Cycle (node 50)
- ~~[13 Tracking reads what the rest of the turn can still use](docs/tickets/m6a/13-tracking-reads-what-the-turn-can-still-use.md)~~
  **Replaced** by the out unification above (owner grill, 2026-12-04). Was: blocked by none (11 done). The missed line of 11 (owner, 2026-12-04), generalized: a
  discard filter or an in-play read tracks a card only while an effect with it can still be
  used this turn (counting cards that can still reach play), so a Basic Fighting Energy
  drawn after Lunar Cycle is used is attached before the shuffle (76.10% → the reference's
  76.48%)
- ☑ [18 A line the engine refuses is skipped, not the whole analysis](https://github.com/tylrpage/porytools/issues/18)
  (owner, 2026-12-05, from the Lucario node 26 report): skips recorded and shown as a warning,
  the sweep over every imported game in CI, ADR 0007. Built: a refused step (or an engine stop
  mid-line) drops its line where it meets other options, alternatives or draw groups; every
  line refused at the root, `NotExact` and `TooBig` stay errors; the answer's `skipped` list,
  the muted note under the odds and `"skipped"` in the report. The sweep runs in CI at 5,000
  positions with a `KNOWN` list (gengar node 158's empty deck pool; the `NotExact` of
  mlucario-ceruledge node 24 and q-dialogs node 18) still to fix; `Draw::groups` no longer
  quadratic
- ☐ [19 A deck search never finds more cards than the deck holds; the line rules pick which part](https://github.com/tylrpage/porytools/issues/40)
  (owner, 2026-12-07, from the sweep's gengar node 158): Hilda with 1 card left takes the
  Evolution or the Energy, compared; the `KNOWN` entry comes off
- ☐ [20 A whole-deck search finds the known top and bottom cards](https://github.com/tylrpage/porytools/issues/41)
  · blocked by 19. They rejoin the pool at the search (it ends with a shuffle anyway; owner,
  2026-12-07), so the record format doesn't change
- ☐ [19 Solver trace, compiled out unless switched on](https://github.com/tylrpage/porytools/issues/42)
  (owner, 2026-12-07): a `trace` Cargo feature replacing hand-added debug prints · blocked by none
- ☐ [20 The report carries the solver's groups and sources](https://github.com/tylrpage/porytools/issues/43)
  (owner, 2026-12-07): draw groups, outcome sources and the harmless stack in "Report issue" / "Copy error" · blocked by none
- ☐ [21 Hariyama never joins a group for In hand goals](https://github.com/tylrpage/porytools/issues/44)
  (owner, 2026-12-07): the `NotExact` at mlucario-ceruledge node 24 (and q-dialogs node 18, if the same cause) · blocked by 19, 20
- ☐ **[owner]** [10 Review](https://github.com/tylrpage/porytools/issues/19) · blocked by 18. Also
  reviews M5's replay knowledge (prizes, deck lists, tops and bottoms) on real games

## M6b — Can attack goal ☐
Spec: `docs/solver.md`, "Can attack goal (M6b)"; `docs/engine.md`, "Continuous effects,
Provides, restrictions, lockouts (M6b)"; [ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md)
(extended), [ADR 0006](docs/adr/0006-support-relative-to-offered-analyses.md). Tickets
01–07 (engine and DSL) go before the M6a review; 08–12 build on M6a's line rules and wait for
it (owner, 2026-12-05). Takes from M8 the cost and provision halves of continuous effects and Special Energy;
damage, HP, Weakness, prevention and prize kinds are declared from here and applied in M8.
- ☑ **[owner + me]** Grill (2026-12-05): Can attack stays one part (going-first rule and
  attack text ignored); Provides as units with type sets (attack costs a matching, Retreat
  Costs by minimal sets, Energy attached by units); one continuous-effect declaration (source,
  target by role, condition, kind); cost modifiers set → additions → reductions, floored at 0;
  rulings on Ability removal (a cycle is `Unsupported`), lockouts ending on the Bench or
  evolving (the opponent's included), Festival Grounds; the opponent's real public board from a
  replay node; `attachEnergy` holds attach triggers; the goal as missing pieces with ways,
  shared limits and pruning by facts of the turn; the builder offers In hand, In play, Energy
  attached and Can attack, combined; support relative to the analyses offered (ADR 0006).
  `GLOSSARY.md` (continuous effect, restriction, lockout, provides; support reworded)
- ☐ [01 Provides: Energy units pay attack and Retreat Costs](https://github.com/tylrpage/porytools/issues/20)
- ☐ [02 Continuous effects in the DSL; cost modifiers](https://github.com/tylrpage/porytools/issues/21) · blocked by 01
- ☐ [03 Support against the analyses offered](https://github.com/tylrpage/porytools/issues/22) · blocked by 02
- ☐ [04 Restrictions: Ability removal, ACE SPEC, Special Conditions](https://github.com/tylrpage/porytools/issues/23) · blocked by 02
- ☐ [05 Lockouts from attacks](https://github.com/tylrpage/porytools/issues/24) · blocked by 02
- ☐ [06 Attach trigger](https://github.com/tylrpage/porytools/issues/25) · blocked by 01
- ☐ [07 "Choose 1" modes](https://github.com/tylrpage/porytools/issues/26) · blocked by 02
- ☐ [08 Pieces, ways and outs, with no draw](https://github.com/tylrpage/porytools/issues/27) · blocked by 01, 02, M6a 10
- ☐ [09 The In play piece](https://github.com/tylrpage/porytools/issues/28) · blocked by 08
- ☐ [10 Draws on pieces](https://github.com/tylrpage/porytools/issues/29) · blocked by 09
- ☐ [11 Turning effects off and clearing conditions as ways](https://github.com/tylrpage/porytools/issues/30) · blocked by 04, 05, 10
- ☐ [12 Builder and page](https://github.com/tylrpage/porytools/issues/31) · blocked by 11
- ☐ **[owner]** [13 Review](https://github.com/tylrpage/porytools/issues/32) · blocked by 01–12

## Work queue (tooling) ◐
The owner's batch workflow: tickets are GitHub issues, queued issues are built one at a time by
`tools/queue/queue.mjs`, and owner calls are parked and answered in `/queue unblock`
(`tools/queue/README.md`). Dev tooling, not part of the site.
- ☑ Issues as tickets, labels, runner, `docs/rulings.md`, the `/queue` skill, ideas, the run lock
  (owner, 2026-12-06 and 12-07); first trial: M6a 18 built unattended
- ☐ [Queue 01 The runner builds in a dedicated worktree](https://github.com/tylrpage/porytools/issues/37)
- ☐ [Queue 02 Keep in step with main and land finished tickets](https://github.com/tylrpage/porytools/issues/38) · blocked by 01
- ☐ [Queue 03 The worktree becomes the only mode, and the rules follow](https://github.com/tylrpage/porytools/issues/39) · blocked by 02

## M7 — Your play vs. best play ☐
- ☐ For each decision the player made in a turn: the odds after their play beside the best
  line found from before it ("You played Nest Ball first: 58%. Best line found: Ultra Ball
  first, 66%"), on request; the solver starts from any node, so a play no line rule proposes
  is valued from the node after it
- ☐ **[owner]** Review

## M8 — Full rules ☐
Prioritised by what analysis of real turns needs (the M6 unsupported lists show which).
- ☐ Rules layer 3: damage pipeline modifiers (attacker's and defender's effects;
  Weakness and Resistance are M4 ticket 12), Knock Outs (the check ladder), prizes (ex,
  Mega ex), promote
- ☐ Rules layer 4: Knock Outs from Checkup, win and lose (prizes, no Pokémon, deck-out,
  Sudden Death); Special Conditions and Checkup are M4 tickets 13–14
- ☐ Continuous and replacement effects: apply the damage, HP, Weakness/Resistance,
  prevention and Prize kinds that card files declare from M6b (the declaration, cost and
  Retreat Cost modifiers and restrictions are M6b); a damage goal's ticket names the kinds it
  reads (ADR 0006)
- ☐ Non-flat attack damage ("200+", "30×", "150-"): the attack's text works out the base
  damage; damage-changing coin flips come before the damage (owner, 2026-11-29). Important:
  it blocks the most-played unsupported card (Mega Kangaskhan ex's Rapid-Fire Combo)
- ☐ Special Energy: provision moved to M6b (01); M8 applies their damage, HP and prevention
  parts (Mist Energy, Growing Grass Energy, Double Turbo-style)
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
- ☑ [cards 01 The solver reads each effect kind in one place](docs/tickets/cards/01-effect-facts.md):
  a new DSL word touches the engine and one facts function (`solver/facts.rs`), not ~25
  solver matches
- ☑ [cards 02 Each DSL word documented once](docs/tickets/cards/02-word-docs-in-dsl.md): the
  existing words move to doc comments in `dsl.rs` plus the skill's table (owner, 2026-12-05)

## M11 — Real-deck regression suite (internal) ☐
The site never shows meta data or decklists: users import their own lists. Real tournament
lists are only a test set.
- ☑ Fetch decklists from Limitless for tests (done in M1)
- ☐ CI runs the native solver over the test decklists: no crashes, results stable across
  changes, a performance budget per deck
- ☐ Report which cards in the test decklists are unsupported, to steer card coverage
- ☐ Refresh the test set on new sets (the daily fetch above)
- ☐ Meta ranking build step (from "Card coverage"; owner, 2026-11-29), folding in the
  existing card orders listed there

## M12 — Game recorder & replays ☐
- ☐ Tool to record a real game into the M3 format (manual entry UI first)
- PTCG Live log import moved up to M3.5; "Odds from here" is M6. The old M9 (mid-game
  analysis) is now M6–M8: analysis always runs on a node of a full record
- ☐ Shareable replay links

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
