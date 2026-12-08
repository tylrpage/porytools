# PTCG Live log import (M3.5)

Anyone can paste the log PTCG Live gives them after a game, add their decklist, and watch
the game in the replay viewer. The importer works out everything the log proves, asks the
player about whatever it can't, and produces a normal game record (`docs/game-format.md`)
with **no guesses** in it ([ADR 0001](adr/0001-no-guesses-in-records.md)). Designed with the
owner in a grill session (2026-11-25). Terms are in `GLOSSARY.md` (Live log, Import, Guess,
Settle, Session).

## Decisions

| Topic | Decision |
|---|---|
| Milestone | M3.5, before the M4 solver: importer, import flow in the viewer, real Live logs as fixtures. The recorder and share links are M12; "Odds from here" is M6. |
| Where it runs | Rust (`solver/`, via WASM), so it shares constraint checks with fold/check and the M4 engine, and `cargo test` runs it over many logs. |
| Input | A Live log **and the player's decklist (required)**. The decklist cuts the number of guesses and lets analysis know what's left in the deck. The opponent's list is never asked for. |
| Who's who | "You" is the player whose draws are named in the log (the opponent's are "drew a card"). Certain, so never asked. Usernames are never stored: the record and UI say You / Opponent. |
| Inference | Over the **whole log first**, forwards and backwards (a later KO discard list can settle an earlier evolve). Then only the remaining guesses are asked, in game order, and inference re-runs after every answer. The player is never asked what the log proves. |
| What's a guess | Only options that lead to different tables now or later. Two copies are the same only with the same attachments, damage, stack and conditions. Skipping a question is only fine if the pick can be marked certain. |
| Clues | Anything that rules options out for certain: costs payable, legal targets, HP vs damage taken before a KO, Weakness, Resistance, damage type, Retreat cost, attack and Ability names, the deck rules (no more than 4 cards of one name, Basic Energy aside: an opponent's mulligan Alakazam is one of the four MEG-56 they played later, not a fifth of another print). A clue only counts when nothing in the game could have changed it (a Float Stone or Air Balloon in play means Retreat cost proves nothing). Wrongly ruling out the right option makes a wrong record, so an extra question is the safer error. |
| Prints | Opponent: asked only when the possible prints differ in game text (`cards.json` already merges identical reprints). Yours: from your decklist; asked only when your list has two prints of one name with different text and the log doesn't say which copy went where. Options only include what the list's counts still allow. |
| No guesses | A finished import has none: every guess is settled by the player. `guessed` and `alternatives` leave the format (see `docs/game-format.md`). `inferred` stays. |
| Your prizes | Hidden information, not a guess. Optional, skippable last question (below). Prizes left unknown stay unknown in the record. |
| Unreadable lines, contradictions | A line the importer can't read, or a point where no option fits the rest of the game (an unknown Live text bug, an unlogged effect, an importer bug): import up to there, show the replay up to there, say what failed, offer **Report a problem**. |
| Card knowledge | A small per-card table inside the importer, each rule tested against a real log, until the M4 effect DSL replaces it (below). |

## The flow (all on `/replay`)

1. **Empty state.** With nothing open (first visit, or after Start over), two zones fill
   the screen side by side (stacked on phones): **PTCG Live log** (the log box, a "Your
   decklist" box, Import) and **Game record** (a record box, Open). Each zone has its own
   samples in a **Sample** dropdown, which fill its boxes: on the Live log side each sample
   fills both the log and its decklist; the record side has the hand-written sample records.
2. **Detection.** Each zone checks what was pasted: a record in the log box ("This is a game
   record: paste it under Game record."), a log in the record box (the same, the other way),
   and anything else ("This doesn't look like a PTCG Live log." / "Not a game record").
3. **Decklist.** A "Your decklist" box, empty (not the Deck page's saved list, which may
   not be the list you played; owner, 2026-11-27). The log is checked against it first: every card you were
   seen with must fit the list's counts, else the import stops with e.g. "Your log shows 3
   Rabsca but your list has 2".
4. **Questions** (below): first the opponent's prints questions, then the card questions in
   game order, then your prizes last (owner, 2026-11-27). Skipped if there are none.
5. **Done.** The record opens in the normal viewer, with **Copy record**. If any card the log
   used isn't in the importer's table, a note lists them: "The import doesn't know these
   cards yet: …".

### Sessions

What `/replay` has open (an import in progress or a finished record, pasted or imported) is
the **session**. It's saved in the browser after every answer and reopened automatically on
the next visit, with no "continue?" prompt. **Start over** (also "New session") is always
in the top bar; it asks for confirmation inside the page, since only one session is kept
for now. Later: several saved sessions to switch between.

### Question screen

- A **question banner** replaces the toolbar at the very top (where Sample and Paste sit),
  in one style for every kind of question: Back, the question ("Which N's Zorua evolved?")
  with its Live log line in smaller text, the count ("2 of 5"), **Show board** / **Show
  question** (panel questions only), **Skip** (card and prints questions), Next, and Start
  over at the end. Skip picks the first option as the panel shows it and moves on; on a
  prints question, the first print and then the next ones until the game fits. Its
  explanation shows on hover or keyboard focus: for players who don't care about recreating
  the game exactly (owner, 2026-11-30). A skipped pick is the player's answer like any
  other, so the record still holds no guess the player didn't make. The samples return when the import is
  started over. The caption row above the board keeps captioning actions.
- The board shows the game just before the action in question. You can scrub back, never
  past the question (later picks may still change). The Log column / Log sheet works as
  usual, up to the question.
- **Which card on the board:** the options get the usual highlight outline plus a "Pick"
  label. Tapping one opens its close-up, which has **Confirm** (only for options; the
  close-up will gain more later). Other cards open their close-up as usual. A question about
  an attached card (which Energy moved, which Tool or Energy was activated) asks whose it
  was: its options are the Pokémon holding one ("Which Pokémon was Basic Grass Energy moved
  from?"), never a panel of identical attached cards.
- **Anything else** (a print, a prize): a panel in the board's place (owner, round 6),
  with the options as card images in a balanced grid, so the banner, the scrub buttons and
  the Log column stay in reach. Its sticky top bar holds its actions (Report a problem,
  Back to your prizes). The banner's **Show board** switches to the board, with the card in
  question outlined at the question when the board can show it (where it is just before the
  action, or its deck if the action draws or searches it; your prizes for the prize
  question); **Show question** switches back, selection kept. Each question opens on its
  panel. Tapping an option opens its close-up with Confirm beside the card (below it on a
  narrow screen), as on the board.
- Confirming a different option replaces the pick. **Next** is disabled until something is
  confirmed, then drawn strongly highlighted. On the last question it's "Finish".
- **Back** returns to earlier questions. Changing an answer re-runs inference; later
  answers are kept if they still fit, else asked again.
- Every option shown fits the whole game.

### The opponent's prints question

Asked first, once per opponent's card name that would get a print question for two or more
copies (owner, 2026-11-27; on the Lucario log four "Which Charcadet was it?" with five prints
each): "Which Charcadet prints did the opponent play?", with "Pick every one you saw. One
settles all their Charcadet questions." The options are every print that fits the whole game
for at least one copy. It's **multi-select**: tapping an option opens its close-up, whose
button (**Add** / **Remove**) puts it in or out of the picks; Next works once one is picked
and the picks fit. "Pick every one you saw" means the opponent played only those prints
(owner, 2026-11-27).
One print settles every copy; with several, a copy is asked about only where the log can't
tell, offering just the picked prints. A name with a print question for one copy only gets
the normal question. A print that would give them more than 4 cards of the name (counting,
per print, the most known at once) doesn't fit, so it's never an option. Picks are checked as you make them (owner, 2026-11-27): the page imports
with them in the background (the next step's import, ~0.1s), and if the game doesn't fit
(only an 80 HP Charcadet print, when 70 damage Knocked one Out) Next stays off and the panel
says "The game doesn't fit with only these: pick more of the Charcadet prints you saw." The
import's own stop ("…go Back and pick more of them.") stays as a fallback. Options are listed
newest print first. Your own prints come from your decklist, so they're never asked this
way.

### The prize question

Last (owner, 2026-11-27), unless all six are known (you took them all), so every other answer
and the whole log narrow its options. A panel of six cards: the ones you took are face up;
the rest face down. Tapping a face-down card lists what it could be, with counts: your
decklist minus every card seen elsewhere in the game, minus your other picks. You fill
prizes in knowing what you took, so a filled-in prize is one of the prizes you **didn't**
take. Leave any number unknown; the button works at any time and reads "Finish" (it's the
last step). A filled-in prize's close-up has **Make unknown**. The board shows the whole game
(it opens at the end of the main line).

- **Options are sorted by how likely each is to be prized**: most unseen copies first (your
  list's count minus the copies the game's end knows: in play, in hand, discarded, taken or
  filled in; with nothing else known a prize is a card in proportion to that). A copy
  shuffled back into the deck counts as unseen again, so this can overrate a card a little.
  Ties go by the odds page's card order: the same `sortEntries`
  (`web/src/replay/prizeOrder.ts`), so a change there carries over.

- **Prizes have no positions.** The log never says which prize was taken, so the six are a
  set: the panel shows six cards, but which face-down one you fill makes no difference.
- **Only what fits is offered** (owner, 2026-11-26): a card is an option, with "up to N",
  only if the whole game still fits with it (and N copies) among your prizes, so the counts
  come out exact. No override for "I'm sure it was X": a card you remember that isn't
  offered means an importer bug, and the list has **My card isn't here: report a problem**.
- Not yet: prizes the log proves without you taking them ("From the log"); rare, since the
  log doesn't show what your searches saw.
- Implementation: `import::prize_question` (WASM `prize_question`) returns the prizes you
  took and the options given the ones filled in, with every other answer fixed. The site
  calls it only on that step. `ImportInput.prizes` holds only the filled-in ones; the
  importer adds the taken ones itself, from a pass with none filled in.

## Prizes in the record, and what analysis assumes

- `setPrizes` holds the identities you filled in. Projection keeps all six face down to you
  until your **first whole-deck search**: before it you knew none of your prizes, including
  ones filled in now.
- At each of your whole-deck searches (Ultra Ball, Poké Pad, Boom Boom Groove; not Bug
  Catching Set, which looks at the top 7) the importer adds a `lookAtDeck`: with `contents`
  if all six prizes are known, without them if any is unknown (you saw your deck, the record
  doesn't know all of it). The log can't tell a search from a top-of-deck look (both read
  "drew …, shuffled their deck"), so this comes from card knowledge. A search that finds
  nothing logs only "- Player shuffled their deck." (an empty Poké Pad in
  `alakazam-igglybuff`); it gets its `lookAtDeck` at the shuffle.
- Analysis (later milestones):
  - before your first search, every prize, known or not, could be any unseen card, and odds
    account for the chance a card is prized;
  - after it, with all prizes known, the deck is known exactly;
  - after it, with some unknown, analysis assumes the unknown prizes aren't any card you're
    looking for, with an asterisk: "Assumes your 2 unknown prizes aren't the cards you
    need."
  The engine does this at each search (M4 18, `docs/engine.md`, "Unknown prizes"): before
  your first search the solver rolls or calls the search's prize chance.
  After your first search the engine assumes it itself, with no chance asked, when the
  record still doesn't know your deck (owner, 2026-11-29).
- The opponent's prizes stay unknown except as they're taken; nothing is asked about them.

## Card knowledge (until the M4 effect DSL)

A per-card table in the importer, each entry tested against a real log:
- **Searches your whole deck** (adds `lookAtDeck`).
- **Unlogged changes**: cards missing from KO discard lists (the KO'd Pokémon itself), and
  cards put back on the deck (M5 06), read from the effect's text: the rest of a look at the
  top N goes on the bottom as unknown cards ("on the bottom of your deck": Recon Directive's
  other card, Ruler's Roar's rest, N minus the cards the look took), and a search that puts
  its cards on top after its shuffle puts that many unknown cards on top (Ciphermaniac's
  Codebreaking: 2, or the pool if smaller). Draws and looks then take the known top cards
  first, then the pool, then the known bottom cards once the pool is empty, as the fold
  does; the next shuffle returns them to the pool, and so does your next whole-deck search
  as you look (its `lookAtDeck`, M6a 21): it can find them (a made-up log,
  `search-finds-bottom`, where Ultra Ball finds the card Recon Directive put on the bottom).
  The opponent's searches get no `lookAtDeck`; a `shuffle` before the search takes its cards
  returns their known cards to the pool (how their look shows in your projection), so the
  search can find them too (a made-up log, `opponent-search-finds-bottom`). Special Red Card's hand
  ("shuffled their hand", "put N cards on the bottom of their deck") goes on the bottom as
  one bottom group with no order (`deck.bottomGroups`, issue #45), for either player: known
  cards stay known there, the rest are unknown bottom cards, and the 3 drawn come from
  above them (made-up logs, `special-red-card-bottom`, `special-red-card-own-bottom`). A
  draw that reaches the group takes the card it names (your own draws) or, unnamed, one the
  record doesn't know, leaving the known ones on the bottom; the next shuffle returns them
  to the pool. A look that puts its cards back on top has no log yet.
- **Log quirks**: Festival Lead prints the damage breakdown twice plus a repeated "- …
  used Do the Wave" line and "- chose Do the Wave"; Ability uses worded as playing the card
  ("played Dudunsparce" = Run Away Draw). Your listed opening hand is your *first* hand:
  after your mulligans the hand you keep is never listed (the `alakazam-*` logs). You saw
  it, so the record's draw of it names every card the game shows later (put down at setup,
  played, discarded, shuffled away by name), and the rest stay unknown. That's certain only
  while those seven are the only unknown cards in your hand, so once another one gets there
  nothing more is learned about the kept hand. Should Live start listing the kept hand, it's
  read instead: the opening-hand list when it isn't the first mulligan's, a "- 7 drawn
  cards." list on the mulligan line, or a second opening-hand line (wording guessed, tested
  on edited logs). One "took 2 mulligans." line can hold both "Cards revealed from
  Mulligan N" lists. A prize can be logged before the Knock Out it's for, with no-op
  triggers in between (Adrena-Brain moving counters for the KO, `alakazam-gengar`). "didn't
  take an action in time." ends the turn.
- **Not in the card data**: a Tool's attack (Mega Rayquaza Cap's Delta Gift, Core Memory):
  the attack is read as the Tool's, its attach taken from the deck.
- **Live text bugs**: damage counters put or moved by an effect name the effect's player
  as the owner, even on the other player's Pokémon ("Player put 22 damage counters on
  Player's Mega Rayquaza ex": Powerful Hand, Cursed Blast, Phantom Dive, Chaotic Pain,
  Adrena-Brain), so the importer looks on the side the card's text says ("your
  opponent's"). Ruler's Roar's "- Player shuffled their cards." names the other player.
  Bellowing Thunder names one Pokémon for Energy discarded from several. Trust what the
  card can do.
- **What can change a clue** (Retreat cost, Weakness, damage), so clues are only used when
  nothing in play could have changed them.

Once the effect DSL exists, these come from each card's effect instead (a search effect
searches the deck) and the table goes. Cards in neither are listed in the finished record's
note, as CLAUDE.md requires for unmodeled cards.

## Parsing notes

- English sentences → actions; sub-entries → changes. A second pass adds rule-implied events
  (prizes, end of turn after an attack, KO discard list gaps), flagged `inferred`.
- Names → prints; attack names → positions on the card.
- What the log reveals: your named draws, the opponent's mulligan hands, cards you shuffle
  away (Judge), and the prizes you take ("Thwackey was added to Player's hand").

## Report a problem

Reporting a bug is always one tap away during an import (owner, 2026-11-26): **Report a
problem** sits in the question banner on every step, in the finished import's toolbar and
in the stop note, and the choice lists have "None of these" / "My card isn't here". It
opens a dialog: a "What went wrong?" box and **Copy bug report**. For now users send the
copied report to the owner directly (no GitHub issue link, owner 2026-11-26). The report is
Markdown: your note, where you were (the prize
question, question N with its line, or finished), the site version (commit), the line where
the import stopped and why, your decklist, prizes filled in, answers so far, and the Live
log with both usernames replaced. A built-in feedback feature replaces it later.

## Tests

The owner supplies real Live logs (`flead-nszoro`, `mlucario-ceruledge`, and 18 games of a
friend's Alakazam deck, `alakazam-*`, tested in `solver/tests/alakazam_logs.rs`), committed with
usernames replaced (`Player` / `Opponent`) under `solver/tests/fixtures/live/`, each with
the decklist it was played with (`<name>.deck.txt`). With its real list `flead-nszoro`
imports with no questions; the tests swap one Applin for TWM-126 (different text) to get
print questions. Each is imported natively in
`cargo test` (`solver/tests/import.rs`) with its answers, and must fold with no
consistency errors. The `flead-nszoro` log holds the owner's motivating example: two N's
Zorua on the Bench, one holding Binding Mochi, and "evolved N's Zorua to N's Zoroark ex"
doesn't say which. Later the Active Zorua's Scratch breakdown lists Binding Mochi and its
KO discards "Basic Darkness Energy, Binding Mochi", so the one that evolved had no Mochi:
settled by the log, no question.

Hand-written logs (owner, 2026-11-26), so every kind of question and clue is covered before
real logs happen to hit them:
- **Question logs** (`q-*.txt` + `q-*.deck.txt`): short legal, plausible games written to
  ask every way a question is shown, split by kind so they're easy to test one at a time
  and don't settle each other (owner): `q-board-you` (your board picks, and a pair where
  an earlier answer changes a later question), `q-board-opponent` (the opponent's board
  picks), `q-dialogs` (prints for both players, one with three or more options, copies in
  your hand, a prize's print, two opponent's Charcadet for the up-front prints question).
  Every log also has the prize question.
  They're in the Live log Sample dropdown only under `npm run dev`. Each test checks the
  log asks exactly those questions, so an inference change can't quietly empty it; one goes
  Back and changes an answer (later answers kept if they still fit, else asked again).
  Not covered yet: see "Live wording still needed" below.
- **Live wording still needed** (owner, 2026-11-27): lines no real log has shown yet, so
  the importer either assumes the wording or can't read it. Each needs a real Live log line
  (the owner sends one when it comes up), then a test over it:
  - ~~**Resistance**~~: seen (2026-11-27, `alakazam-mgolisopod`, `alakazam-mlucario`):
    "Player's Genesect took -10 less damage because of Grass Resistance." (Live writes the
    minus), read as assumed.
  - **Damage to a Benched Pokémon**: seen as a sub-entry ("- Player's Kadabra took 100
    damage.", Cruel Arrow, `alakazam-ragingbolt`) with no copies to tell apart; still
    needed: two copies there that differ.
  - **A Knock Out between two damaged copies** of one name that differ from each other (in
    attachments, say), so the KO line has to settle or ask which one was Knocked Out.
    Copies that don't differ are merged, so they never need it.
- **Inference pairs** (`solver/tests/inference.rs`): for every clue a tiny log in two
  versions, one where the clue settles the choice (no question) and a twin where it's
  missing or blocked (the question is still asked). Backward inference is covered the same
  way, with the settling line later in the log.

## Implementation

`solver/src/import/` (WASM: `import_live(log, cards, input)`, `is_live_log(text)`):
- `log.rs` reads sentences into entries (main line, "- " sub-entries, "•" lists). The two
  usernames come from the opening-hand lines; You are the one whose hand is listed. A line
  it can't read ends the entries there.
- `build.rs` makes one pass: entries → actions, each change applied to a live state as it's
  built (the fold's own `apply_change`), so every pick sees the table as it is. Where the
  log allows more than one table it makes a **choice point** (which copy, which print).
  Options that lead to the same table (same card; for a Pokémon the same stack,
  attachments, damage and conditions) are merged first, so they're never choices. A pick
  proven wrong later (a fold error, or a clue: a damage breakdown naming a Tool the
  attacker lacks, a Knock Out list that doesn't match, a Weakness, too little damage for a
  KO, more copies out than the list has) ends the pass as a contradiction. Clues in
  `build.rs`: attack cost payable with the Basic Energy attached; Retreat Cost equals the
  Basic Energy discarded; Weakness and Resistance lines (and their absence, on the Active)
  agree with the target's card and the attacker's type; enough damage for a Knock Out; the
  Knock Out discards; a Pokémon put into play or evolved this turn can't evolve; one Tool
  per Pokémon; no more than 4 cards of one name (`check_copies`, below). Each is skipped when a card in play has text about it (`could_change`: "cost",
  "retreat", "weakness" / "resistance" / "type", " hp", "evolve", "pokémon tools"), so it
  errs towards an extra question. The Resistance wording is assumed until a real log shows it
  (Tests, "Live wording still needed").
- `mod.rs` searches: the first line of picks that fits the whole log (depth-first,
  backtracking from each contradiction), then, for each choice in game order, whether any
  other pick also fits the whole log. If not, it's settled; if so, it's a question, with
  every option that fits. Answers are keyed by log line and slot, fixed for the next run,
  and dropped if they no longer fit.
- The 4-copy rule (owner, 2026-11-30; the rulebook's deck rules: at most 4 copies of a card
  by name, Basic Energy aside): copies with different game text are different cards,
  and so are copies known at once, so per name a player's deck had at least the sum, over
  its texts, of the most of that text known at once. `build::check_copies` keeps that per
  player after every change that names cards, and a sum over 4 is a contradiction. For you
  it never fires on a legal list (your prints already count against the list); for the
  opponent it settles prints: in alakazam-mirror their mulligan reveal's Alakazam was asked
  (TWM-82 or MEG-56) though their four later Alakazam all used Psychic Draw (MEG-56), so the
  record held 5. That contradiction comes long after the pick that caused it, so the search
  backtracks from it only to choices that can change it: a print of that name, or copies
  that hold different texts of it (`Point.names`); the choices in between are skipped. That
  skip is argued, not proven, and has two known holes, neither seen in a real log
  (closed as not planned 2026-12-06; the ticket text is in git history, `aef5e9b`, `docs/tickets/m5/08-copy-limit-backtracking-exact.md`): a choice whose options
  don't differ in that name yet can decide which Pokémon a copy ends up on, which a later
  pick by something else then shuffles into the deck; and once every option of a choice
  has failed, only the last failure's blame counts (`Backtrack::next`). A plain full search
  can't stand in for the skip: on alakazam-mirror it needs millions of passes to find the
  fit, and can't rule an option out at all; tracking which choices touched each card, done
  simply, blames nearly every choice (the ticket has the details). The one ACE SPEC per deck rule settles nothing yet: no name has both ACE SPEC
  and other prints.
- Running out of passes (`MAX_PASSES`) is our limit, never the log's: the import stops with
  a message saying so, not "doesn't fit", and an option the search couldn't rule out before
  running out stays in its question. The budget counts every pass of one `import` call (the
  prize pre-pass included), and is sized so a run that uses it all takes about 5 s natively
  (60,000; a real import needs up to about 13,000).
- A line that doesn't fit while a card the importer doesn't know (not in `table::KNOWN`) has
  its effect (a card played or activated, a Pokémon's Ability) blames only that line's own
  choices: what an unknown card did can't be fixed by an earlier pick. With no choice on the
  line, the stop is hard, so the import stops there at once and names the card ("doesn't
  know what Prism Tower does yet") instead of searching every earlier pick until the budget
  runs out (dhelmise-dipplin with one line changed: 32 s and "gave up" before, now instant).
- "played X." with X the Stadium in play is using it (`useStadium`; a Stadium can't be played
  with one of the same name in play), its lines placed like any card's, from its text when
  the table doesn't know it (dhelmise-dipplin: Prism Tower's discard 2, draw 1).
- Speed (round 5, #17): the search makes thousands of passes on a long log, and most change
  only a late pick, so `build::Search` keeps the last pass and the builder as it was before
  each entry where a pass made a choice; a pass picks up from the latest saved builder whose
  earlier picks come out the same, rather than reading the log from the start again. It ends
  exactly as a pass from scratch, and counts as one towards `MAX_PASSES`, so results don't
  change. Also: the fold's consistency check uses a bitmap of ids, card lookups by print a
  hash map, and `Cards::mentions` (behind `could_change`) remembers its answers per card.
  `examples/import_timing.rs` times the import flow on the fixture logs (`dump` prints every
  result as JSON, to check a speedup changes nothing).
- The site runs `import_live` and `prize_question` in a Web Worker (`web/src/game/
  importWorker.ts`, through `importRunner` in `solver.ts`) with its own copy of the WASM, so
  the page stays usable; while an import runs, the step before stays on screen, inert, and
  "Importing the game…" shows in a status region (at once on the first import, after 300 ms
  on later steps). The import runs again only when the input's contents change. Without a
  Worker (tests under jsdom) the same calls run synchronously while rendering.
- `table.rs` is the per-card table; `cards.rs` reads the needed cards from `cards.json`
  (the site passes only the cards named in the log or the decklist).
- Copies of your cards that only ever sat in your hand still get a print question when
  your list has two different cards of that name (owner, 2026-11-26: they change your
  hand, which analysis reads). Playing one of them asks which went where ("Which Riolu went
  to the Bench?") only while the hand holds copies of more than one print; with one copy
  left, it's the print already settled or answered for it (owner, 2026-11-27).
- Which Pokémon used an Ability isn't asked when the Ability's text never says "this
  Pokémon" (Lunar Cycle): the only difference is which one the board marks as having used
  it, and that resets at the end of the turn (owner, 2026-11-27). It's a quiet choice
  (`Point.quiet`): the search still tries each copy, so the log settles it when it can.
  A once-a-turn Ability ("Once during your turn") is never offered for a Pokémon that
  already used it this turn (`queries::abilities_used_this_turn`; evolving or leaving play
  makes a new Pokémon). A limit on the player ("You can't use more than 1 Lunar Cycle
  Ability each turn", or an Ability with "Last-Ditch" in its name) makes a second use that
  turn a contradiction, whichever Pokémon it is (`queries::ability_uses_this_turn`). The
  board shows "Ability used" on the Pokémon that used it until the turn ends.
- Copies of one name that arrive together (an opening hand, a draw of 8, a mulligan
  reveal) take their prints in a fixed order and count against your list as a group, so two
  Riolu of different prints drawn together aren't asked about: whichever is called which,
  the hand is the same.
- A prize you take is known from the log only by name: if your list has prints of that name
  with different text, the build pass asks which it was. A prize you filled in is never the
  one taken (you fill prizes in knowing what you took), so there's no "which prize was it?"
  question: a taken card is a prize known from being taken, else an unknown one. Unknown
  prizes are set aside last, since an unknown card leaving the deck makes the rest of the
  deck unknown.
- The opponent's prints question: `mod.rs` groups the per-copy print questions by name
  (`Point.opponent_print`); a name with two or more becomes a `PrintsQuestion` in
  `ImportResult.prints`, its options the prints that fit any copy (each print not already
  seen fitting is tried at each copy, with nothing else fixed). The answer is
  `ImportInput.played`; `build.rs` then offers only those prints for every copy of that
  name, keeping the choice's slot even when one print is left, so later keys on the line
  don't move.
- The site's session (`web/src/replay/session.ts`) keeps `played`, `answers`, `prizes` and
  a `stage` (prints → questions → prizes → done); older saves are migrated on load.

## Later

- Several saved sessions to switch between.
- A fuller record capture (the M12 recorder), which fills in what a Live log can't (prizes).
- Share links (M12); a site feedback feature in place of copying a bug report.
