# Replay viewer (visual)

The design for `/replay` as a picture of the table rather than text. Settled with the owner
on 2026-11-24 (`/grill-with-docs`). PTCG Live's portrait and landscape views and Limitless's
tabletop were the references; we borrow their layout ideas, never their art or look.
Terms follow `GLOSSARY.md` (action, change, log, viewpoint, branch).

## Page
- Full width, filling the window height under the site header, so the board never scrolls
  the page. The disclaimer footer stays below it.
- **Toolbar** above the board: sample buttons; "Paste a record" (opens a dialog); a
  **Viewpoint** menu (Both players / Player 1 / Player 2), shown only for all-seeing records
  (see Knowledge below);
  `check` problems as a warning count that expands into the list.
- **Two views, picked automatically** from the window's shape and width, no toggle:
  - **Horizontal** (landscape and wide enough for board plus log): the log is a column on
    the right, always visible. The timeline spans the board's width.
  - **Vertical** (everything else): top to bottom, toolbar; opponent's hand strip;
    opponent's side; Stadium line with the caption; your side; your hand; timeline and
    controls with a **Log** button, at the bottom where thumbs reach. The Log button opens
    the log as a full-height sheet over the board, closed with ✕. Tapping an entry jumps
    to that action and closes the sheet.

## Board
Laid out like the official playmat: prizes left, deck and discard right, the Active Spot in
the centre with the Bench behind it, the Stadium on the middle line. The top player is
mirrored top to bottom only (Active nearest the middle line), so both players' prizes are on
the left and both Active Spots line up. Drawn in porytools' own plain style from the theme tokens (light and dark mode),
with none of Live's art, mat, badge shapes or colours.

- **Who's at the bottom:** the record's viewpoint player. For all-seeing records Player 1,
  unless Viewpoint picks Player 2, which flips the board.
- **Card faces:** the small image from `cards.json` (TCGdex / pokemontcg.io CDN, never
  hosted). No image: a drawn placeholder face with name, HP and type.
- **Card backs:** our own CSS-drawn neutral back, never the official one: wide, faint
  diagonal stripes and a bold lowercase "p" (the header logo's font), both scaled to the
  card, the "p" placed so its bowl is at the card's centre. A placeholder. Used for the deck, prizes, the opponent's hand, unknown cards and
  face-down Pokémon.
- **Pokémon in play:**
  - Damage as a badge with the damage amount (no remaining-HP figure).
  - Attached Energy as small coloured type circles drawn by us (not the official symbols).
  - Tools as a small card peeking out.
  - Earlier evolution stages barely showing underneath, about a card border's width, just
    enough to see there are cards there.
  - Asleep / Paralyzed / Confused rotate the card as on a real table; Poisoned / Burned get
    markers. Every condition also has a text label (rotation alone isn't accessible).
- **Bench:** one row that shrinks its cards to fit up to 8 (Area Zero Underdepths).
- **Stadium:** a slot two cards wide, since a Legendary Stadium is 2 cards side by side.
  Centred on the middle line, which takes no height (the areas are one gap apart and the
  caption's opaque pill sits over the Active cards' edges), so it reaches into both areas. Horizontal view: a full card wide, half a card in from the left, with both prize
  stacks starting clear of it. Vertical view: three quarters of a card, just right of the
  prize column.
- **Prizes:** a stack straight down the left side with a count; face up where the
  viewpoint's player knew them (Knowledge, below).
- **Deck:** a back with its count; a known top or bottom card shows face up on the pile.
- **Discard:** the top card face up with its count. **Lost Zone:** only when not empty,
  next to the discard.
- **Hands:** the bottom player's hand is a row of full-size cards, centred, that scrolls
  sideways when it doesn't fit (like Limitless's tabletop); a vertical mouse wheel over it
  scrolls it too. The top player's hand is a thin centred strip of small backs; known cards
  face up, still small; tapping it lists them. No hand label or count, so the cards get the
  height; each player's name sits in their area's outer corner, over the board.
- **Fixed size:** every row of the board has a fixed height in card sizes, so neither
  player's area changes size during the game (hands arriving, highlights, conditions) and
  the board never shifts while scrubbing. The areas share the spare height, split evenly
  either side of each mat (edge to mat = mat to hand); the grey gap around them is the
  same on all four sides. Special Condition labels sit over the card.
- **Tapping** a pile or a hand opens a list of its cards (with known deck top / bottom).
  Tapping or clicking a card opens a close-up (the small image scaled up). No hover
  previews on the board: the cards are already pictures.
- **The current action:** the cards it moved or changed get an outline (one style on every
  card, following the card's rounded corners; prizes and the opponent's hand per card, not
  as a group), and a one-line
  caption of the action sits over the Stadium line (like Live's banner). Results show where
  cards ended up: Poké Pad highlighted in the discard and the found card in the hand; a
  Stadium in its slot; a Tool on its Pokémon. Cards only looked at or revealed, that don't
  move (Pokégear 3.0's look, a card revealed from hand, an opponent's hand revealed), and
  known cards put into a deck (where they can't be highlighted), appear as a small strip of
  cards in the caption, with any that stay on the board highlighted. A search's look at the
  whole deck is never shown: the found cards are highlighted where they went (Ultra Ball:
  the hand; Buddy-Buddy Poffin: the Bench). Not for revealing the starting Pokémon: they're
  face up on the board already. No animation in this pass.
- **Being played:** a played card enters and leaves the pending zone inside one action, so
  there's no display for it. Fallback: if a record ever leaves cards there between
  actions, they show in the centre so nothing silently disappears.
- **Support and review (M4 16):** an unsupported card (`card-support.json`, below) gets a
  small circle-with-a-slash badge in its top left corner wherever it shows full size: a
  Pokémon in play, an attached Tool, the hand, the Stadium, a log thumbnail, a close-up's
  card lists; its label adds "unsupported"
  ("Bench: Mega Lucario ex, unsupported"). The close-up says what has no effect: "Unsupported:
  Aura Jab and Mega Brave have no effect yet." for a Pokémon's parts, "Unsupported: it has
  no effect yet." for a whole Trainer (a Special Energy also "provides no Energy"). A
  draft's close-up says "Not yet reviewed"; drafts get nothing on the board or in the log.
  Support info (the badge, "unsupported" in labels, the close-up's "Unsupported: …") shows
  only with analysis, where it matters to the user (owner, 2026-11-29/30). Built (M6 06): the
  viewer loads the support data the first time the Analysis tab or sheet opens, and the
  board gets it only while one is open (the marks come from the data, so drafts say "Not yet
  reviewed" only then too); the viewer works when the file can't load.
  The site reads each card's support and review from `web/public/data/card-support.json`, which
  `cargo test` writes from `cards.json` and the card files (`cards::support_data`); CI
  checks it's current, and a cards.json test checks every card has one.
- **Accessibility:** every zone and card has a label ("Active: Dartrix, 20 damage, 1 Grass
  Energy, Asleep"). This replaces the old text board.

## Log
- Oldest first, under turn headers ("Setup", "Your turn 2", "Opponent's turn 2"),
  auto-scrolled to keep the current action in view. Actions after the current one are
  dimmed; tapping any entry jumps there.
- Each entry: a thumbnail of the action's main card (none for e.g. "drew 7 cards"), and the
  sentence with player and card names in each player's colour (theme-derived, both
  modes). The action's changes are behind a chevron, opened automatically on the current
  action. Card names keep their hover preview; thumbnails open the close-up.
- `inferred` stays in the record but isn't shown (owner, 2026-11-27). (`guessed` existed
  until M3.5; records no longer hold guesses.)
- Branch switches ("↳ branch label", "Back to the main line") stay in the log.
- UI text says "action", never "event".

## Timeline and controls
- **Timeline** in place of the slider: a horizontal bar split into turn segments, each
  tinted with that turn's player colour (Setup neutral). **KO markers** coloured by whose
  Pokémon was Knocked Out; **branch markers** where a branch leaves the line shown. Hover
  or long-press names a marker ("Psyduck Knocked Out").
- A vertical line with a handle marks the current position; drag it, or click the bar to
  jump. It is a real slider for keyboard and screen readers ("Action 12 of 40, Your turn
  2").
- **Prizes:** a stack at a full stack's spacing, starting by the middle line, so it shrinks
  from its far end as prizes are taken. The count is on the corner by the middle line.
- **Buttons:** previous turn, previous action, next action, next turn, as SVG
  icons (`replay/Icons.tsx`: bar and two arrows for turns, one arrow for actions). No
  first/last buttons (owner feedback); Home / End still jump there.
- **Keys:** ← / → step, Shift+← / → jump turns, Home / End.

## Knowledge (M5)
Settled with the owner on 2026-11-30 (`/grilling`). The board shows only what could be known
at the node, by the viewpoint's player or players, during either player's turn
(ADR 0003). Numbers are what's certain, never a likely guess.

- **Viewpoint is whose knowledge is available.** Player 1 / Player 2: that player's
  projection. **Both players** (was "Everyone"): every fact either player knows at that
  point, both hands included, but not what neither knows (prizes stay face down until
  their owner's first deck search, unsearched deck contents stay unknown). The record's
  full truth never shows in the replay view; it stays on the internal test board.
  Built (M5 04): each side is taken whole from its owner's viewpoint (owner call: a player
  knows at least as much about their own cards as the opponent does; the rare opposite
  case is ignored). Rust `knowledge_for(record, node, Viewpoint::Both)`; the board state is
  each side of its owner's projection, each card as its owner knew it.
- **Your prizes** are face down until your first full deck search (`hasSeenDeck`: any
  look at your whole deck, even finding nothing; not a look at the top N, nor the
  opponent looking at your deck). Then they show face up as a set (no "Order not known":
  prizes have no order that matters). No prize odds on the board.
  Built (M5 01): `knowledge(record, node, viewer)` in Rust (`game/knowledge.rs`, WASM
  `knowledge`) returns a `Knowledge` per node; the viewer asks for the current node only.
  Setting the prizes out names none in the log either, under any viewpoint.
- **Your deck list:** Top, Bottom (when known), **Known in your deck** (cards that must be
  in the deck and can't be prizes: a card shuffled back from your hand, the rest of a
  Ruler's Roar), **Not seen yet** (every card that could still be a prize; before your
  first search they're in your deck or prizes). Your prize list shows the same Not seen
  yet group, with a line under its heading: "47 cards: 41 in your deck, 6 in your
  prizes". No per-card odds. When only one group has cards, its heading is the only
  title; "Order not known" under the deck's own sections, never in a prize list.
  Built (M5 02): `Knowledge.players[p].ownDeck` for the viewer's side (both under Both
  players). The one group's heading becomes the list's title ("Not seen yet", "Known in
  your deck (44)"), its lines under it; after the first search the prize list is "Known in
  your prizes". Before any prizes are set, the whole deck is Known in your deck. The split
  line shows in the deck list too.
  Owner feedback (2026-11-30): Not seen yet is only for before your first deck search.
  After it, a Live import with prizes the log never names (the prize question skipped)
  lists the prizes as one group, Known in your prizes (6), those ones face down in it. The
  deck list doesn't split around them (owner, 2026-11-30): they count in Known in your
  deck (`OwnDeck.unnamed_prizes`), "Includes 2 prizes the log doesn't name", as the
  solver counts them in the deck (Analysis, below). The record holds no guess about which cards they are.
  "Order not known" shows only beside a known Top or Bottom; otherwise it's implied. No counting
  argument (4 copies unseen, 3 prizes left, so 1 must be in the deck) for now.
- **Known top and bottom** come first in the list; a known top card shows face up on the
  pile, until the next shuffle.
- **The opponent's deck list:** Top, Bottom (when known), **In their deck or hand** (every
  card of theirs that went into their deck or hand while you knew it, including the face-up
  cards in their hand strip; one copy leaves when that card is seen coming out of
  their deck or hand: played, discarded, revealed by a search, prized; it isn't cleared by
  their draws), then **Seen this game** (per card, the most copies of theirs known at one
  moment, as a plain number). Their prizes stay face down unless revealed. Deck and discard
  counts are on the piles.
  Built (M5 03): `Knowledge.players[p].opponentDeck` on a single viewer's opponent's side
  (none under Both players: both hands are known there). Groups go by print: a record holds
  settled prints (the import settles them by inference and questions, and a print that would
  give the opponent more than 4 of a name doesn't fit), so two prints of a name are two cards
  (owner, 2026-11-30; it went by name at first because an import gave the alakazam-mirror
  opponent 5 Alakazam). In their deck or hand says "Order not known"; with nothing known, the
  list is "Deck (n)" and that line. Every pile with no known order now says "Order not
  known" (was "Any order"), except prizes, whose order never matters (owner, 2026-11-30).
- **Analysis** (M6) goes in the log's place: on wide screens the right column gets tabs
  **Log | Analysis**, so the board stays beside the line tree; on narrow screens a second
  bottom button opens it as a sheet like the log. The knowledge above stays on the board,
  not in the Analysis tab. Its design is the next section.

## Analysis, Studies and notes (M6)
Settled with the owner on 2026-11-30 (`/grilling`). The solver's side is `docs/solver.md`;
terms (Study, Note, Goal, Line, Line tree) are in `GLOSSARY.md`. Whatever is open in
`/replay` is a **Study**: a record, the goals set at its nodes and notes. (Not
"questions": those are the import's.)

### Getting in and out
- **Start screen** (nothing open): **PTCG Live log** (as now; a finished import is a Study
  with no goals or notes), **New from a decklist**, **Paste a Study** (replaces Game
  record; a bare record opens as a Study with no goals), and the samples.
- **New from a decklist:** a decklist box, filled in from the deck last typed on the deck
  and odds pages, and **Open**. It makes a Study whose record is node 0 of a new game: setup
  odds are goals set there (`docs/solver.md`, One flow).
- **Toolbar while a Study is open:** **Copy Study** (copies the code; a "Copied" tip
  confirms) and **Start over**. No paste while a Study is open: Start over, then paste.
  Start over's confirm says "This closes the Study. Copy it first to keep it." when the
  Study has goals or notes.
- The one Study open is saved in browser storage after every change, as the session is now.
- The **odds page** links here ("Odds from here": New from a decklist with its deck filled
  in, through Start over's confirm when a Study is open). The replay view never links to
  the odds page.

### The node 0 board
A new game from a decklist alone: your 60-card deck on its pile, empty mats, and the
opponent's area only their name ("Opponent"), since the passive opponent's cards are
unknown. The log has one entry, "New game from your decklist", under Setup; the timeline is
a single point and the scrub buttons are disabled.

### The Analysis tab
- **This node's goals**, each a card: the goal in words, the horizon, the thinning option
  (a dropdown that reruns the goal, `docs/solver.md`, "The thinning option"), the result and
  its line tree (folded). Under them **Add a goal**. With no goals here, the tab
  says "Ask how likely you were to reach a goal from here, and how." and the builder is
  already open. At the bottom, "3 more goals in this Study": links that jump to their
  nodes.
- **Which tab first** (wide view): Log for an import or a Study with no goals;
  Analysis for New from a decklist or a Study with goals at its first node. After that
  the user's pick is remembered (browser storage, a convenience).
- **Phone:** a second bottom button, **Analysis**, opens it as a full-height sheet like the
  log. Tapping a line tree row closes the sheet and shows the board there; reopening comes
  back to the same place in the tree, scroll included.
- **Whose knowledge:** always the turn player's, whatever Viewpoint shows (on an
  all-seeing record either player's turns can be analysed). On an imported Live record, a
  node in the opponent's turn shows "Analysis runs on your turns" and a button to your
  nearest turn. Setup nodes of an import use the node 0 form (below), with who goes first
  fixed by the record.
- **Support marks** (the unsupported badge, "unsupported" in labels, the close-up's
  "Unsupported: …") show while the Analysis tab or sheet is open, and only then. The support
  data loads the first time it opens.
- UI text says goal, line, odds; never "question" (the import's word), "solver", "Study
  analysis" or "called".

### The goal builder
- The odds page's form: rows of conditions, "or" within a group, "and" between groups
  (`(A or B) and C`). Each row starts with a **part**, and the rest of the row follows it:
  - **In hand**: at least N of a card or group (`CardSelect`).
  - **In play**: at least N of a card or group, and where: In play / Active / Bench; a
    Stadium is In play only.
  - **Can attack**: a Pokémon name from your deck, then one of its attacks.
  - **Energy attached**: at least N Energy of a type, or Any, on a Pokémon name.
  - The four are offered from M6b 12 (`docs/solver.md`, "Can attack goal (M6b)"). Which
    combinations the line rules answer is the solver's call: one they don't answer yet
    (Energy attached alone, In play of 2 or more, an `and` whose In hand part doesn't hold
    yet) runs and says **Not available yet**. **Played this turn** (M6 22) is not offered.
- Pokémon are picked **by name**, never as a card on the board: a goal is about the next
  Dragapult ex as much as the one in play, and node 0 has no cards in play.
- **Groups:** the built-ins (Pokémon, Basic Pokémon…) and custom groups made in the
  builder (**New group**), saved in the Study with the goal.
- **Horizon:** **This turn**; "by the end of" goes without saying. Next turn is shelved
  (M6a): a stored Next turn goal keeps its horizon and its small line, "If your opponent does
  nothing on their turn" (built M6 14), but isn't answered. At
  the "Ended your turn" node, This turn analyses from just before the turn ended ("what
  could I still have done"). At node 0 and an import's setup nodes: **By your turn 1** /
  **By your turn 2**, and **Going first** / **Going second** per goal, so one setup
  record compares both (an import fixes it: no going choice, and the result names the
  record's, "By your turn 1, going first"; built M6 15). The small line "If your opponent
  does nothing on their turn" shows when one of their turns comes first: by your turn 2, or
  by your turn 1 going second.
- **Find odds** runs it.

### Running
- A goal runs when set (Find odds). Opening a Study reruns its goals only when
  you reach their node; results are kept until you leave the page, never saved.
- **One search a goal**, in one Web Worker (`docs/solver.md`, "Running it"); no split across
  workers, no estimates, no "About" anywhere. The worker runs the line rules (`docs/solver.md`,
  "Line rules and draw groups") within the position cap; the site never runs the reference
  search.
- While it runs, its card says "Finding odds…" with the time so far ("12s", "4m 05s", "1h 02m"),
  the **estimated time left** once it means something ("about 20 s left", "about 12 min left",
  "about 2 h left"; `docs/solver.md`, "Running it"), and **Cancel**, which stops it at once.
  Other goals wait behind it ("Waiting"). No partial number: a half-searched
  number misleads. Moving to another node doesn't cancel it.
- Past the position cap or the memory cap (safety limits, M6b 47), or out of memory, the
  card says **"Too big for now"**: no number, no estimate, and
  no other line: the widest draw the line rules built is in the Analysis report only
  (`docs/solver.md`, "Running it"; owner, 2026-12-10).
- A goal of a horizon this version can't answer (a saved Next turn goal, and every setup
  goal: By your turn 1 / 2, owner 2026-12-04, until the line rules cover the opening hand and
  the opponent's turn) says **"Not available yet"** and runs nothing. The builder still offers
  the setup horizons. A goal of this turn always runs; when the line rules don't answer its
  parts yet, the run ends in **"Not available yet"** too (M6b 12), with no Report issue.
- A node before the player's first deck search answers like any other (M6a 09): the first
  search's prizes are a chance step.
- A goal that already holds at the node: "Already true here", no number, no line tree.

### A result
Top to bottom:
1. The goal in words and its horizon ("This turn"; "Next turn" with "If your opponent does
   nothing on their turn"; at node 0 "By your turn 2, going second").
2. "Best line porytools found" over the number: **64%**. A 0% answer because a piece of a
   Can attack or In play goal has no way left this turn (`docs/solver.md`, "Pieces and ways")
   says which under the number, in one line: "No way to get 2 more Energy onto Mega Lucario
   ex this turn", "No way to get Mega Lucario ex into the Active Spot this turn", "No way to
   get Mega Lucario ex into play this turn" (M6b 12). An In play or In hand piece reads as the
   goal words its part: a group by its name and the part's place ("No way to get 3 Basic
   Pokémon onto the Bench this turn"), a count with some in play by how many more ("No way to
   get 2 more Dreepy into play this turn"; M6b 45). Other 0% answers have no such line. Whole percents; "<1%" and ">99%",
   never 0% or 100% unless exact. Under it, "With your choices: 52%": the odds with the
   options picked in the line tree (the best where none is picked), every draw group weighted
   by its chance; picking a draw group doesn't change it (M6a 07, owner 2026-12-04).
3. Each of the next lists is one collapsed line (`<details>`) with a count: "Outs (4, 1
   unsupported)" opens to one list, "Riolu (unsupported), Ultra Ball, Fighting Gong, Lunar
   Cycle (Lunatone)": the goal's outs in the deck, in the hand (goal cards too) and in play
   (`docs/solver.md`, "Outs"), each card named once, an Ability in play by its name and its
   Pokémon's, an unsupported one marked "(unsupported)" (M6a 17; one list, owner 2026-12-04). "Outs: none" (not collapsed) when no card can get there (M6 22). Then "Not
   considered (1)" when cards with a card file have an effect no line rule classifies: the
   solver never plays them (`docs/solver.md`, "Outs").
4. "Card support: 2 unsupported cards · 3 not reviewed yet", opening to "Unsupported cards
   (treated as blank): …" and "3 cards aren't reviewed yet".
5. "Includes 2 prizes the log doesn't name: the odds count them as in your deck." when the
   record leaves prizes unnamed after the first search (`docs/engine.md`, Draws from an
   unknown deck).
6. An asterisk on the number after cheats (M9).
7. The line tree, one line with pickers ("The line tree" below).
8. **Report issue**, apart from the rest by a rule and space (an answer, "Already true here" and "Too big for now"; never "Not
   available yet"): opens a box ("Please fill in what lines of play are missing, or what looks wrong") and **Copy**,
   which puts the versioned feedback JSON on the clipboard (`docs/solver.md`, "Missed
   lines"; `web/src/replay/feedback.ts`). Its `answer.line` is the likeliest line in log
   sentences, `outs` the card names, the Study code the whole Study; `notConsidered` the
   Not considered card names; `cardSupport` is the card-support data version.

### The line tree
One line at a time, never nested (M6a 07; `docs/solver.md`, "The line tree"; the rule is in
`docs/ux-guidelines.md`):
- Rows run top to bottom. An **action row** is one action, in its log sentence with its
  thumbnail ("Played Ultra Ball, discarding Drakloak and Iono; put Dreepy into your hand"): a
  card's play and its choices are one row, never a row per engine command. Every action of
  the line has its row, a choice with one answer included (Lunar Cycle's discard with one
  Basic Fighting Energy in hand is in its row's sentence).
- A **decision with options** is a picker titled "Your play" (solid, accent border): each
  option in words with its odds,
  the best first ("Play Ultra Ball · 89%", "Keep Ultra Ball for the shuffle · 87%", "Take
  Judge · 52%", "Use Lunar Cycle · 70%").
- A **chance step** comes after the row of the play that causes it (Lillie's Determination,
  its sentence naming what the group drew; with "No way to the goal" picked, a plain "Play
  Lillie's Determination" row). It is a picker titled "If you draw" (or "If your deck still
  has", "If the coin flip is"; dashed and muted, for looking, not choosing): each draw
  group by its outs with its chance and its odds after ("Riolu, a search for Solrock · 15% →
  100%", "Riolu or Solrock, Basic Fighting Energy · 3% → 70%", "Basic Fighting Energy, 1 thinning
  card · 35% → 13%", "No outs · 1% → 28%"),
  likeliest first, then "No way to the goal · 2%", which ends the line. Groups with the same
  outs, thinning cards and odds are one entry (`docs/solver.md`, "Built (M6a 07)"). Under it, "For example: …", the hand the line deals for that group, the
  cards the group's name counts in a muted orange ("2 Fighting Gong").
- The first deck search's **prizes** (before it they are unknown, M6a 09) are a chance step
  titled "If your deck still has": each group by the goal cards it leaves in the deck, up to
  what the goal is short ("Riolu · 99% → 100%"), then "No way to the goal" (every Riolu
  prized). No "For example": its example's cards would be the prizes.
- A **play choice is one group** with the plays made only because it is picked (play Ultra
  Ball: the picker, Ultra Ball's row and benching Makuhita): a rule down its left, then a gap
  before the plays every option makes (Lillie's Determination).
- Picking another option or group rewrites every row below at once (the solver valued them
  all up front); a picker that exists only under one option appears only then.
- A play whose draw comes once the goal holds (Enriching Energy attached last) ends the line:
  its row in words ("Attach Enriching Energy to Riolu"), then "Goal reached"; the draw isn't
  shown (M6b 21). No step sums outcomes into "N others".
- It opens on the **default line**: the best option at each decision, and at each chance step
  the likeliest group that can still reach the goal. A line ends "Goal reached" or "Can't
  reach the goal".
- **Clicking an action row** puts the board there: the line as picked opens as a branch of
  the record, dealing the example hand of each group picked, shown in the log as branches are
  ("↳ Play Judge, then if you draw Riolu (34%)") and as a branch marker on the timeline; the
  row shown is highlighted. **Back to the main line** (or Esc) returns to the goal's node.
  Lines are temporary: never in the Study, gone on reload or Start over, and they take no
  notes. The picks and the tab's scroll are kept by the page, so a phone's sheet reopens
  where it was.

### Goals and notes
- A goal card has **Edit** (reopens the builder with its goal and horizon; Find odds
  replaces it in place and reruns, keeping its note) and **Delete** (at once; asks first
  only if it has a note). More goals at a node: Add a goal again.
- **Notes:** plain text, about 500 characters, with a count near the limit. A main-line
  node's note (the start entry, under Setup, included: node 0 of a new game takes one):
  **Add note** inside its log entry's chevron; once written it shows under the
  entry, always visible, with Edit and Delete. A goal's note: a text box on its card.
- **Markers:** the timeline gets a note marker and a goal marker where a node has
  them; log entries get a small note icon and goal icon (our own SVG, labelled). The
  log's goal icon jumps there and opens Analysis.

## Built (choices made while building)
- Player colours go by seat, not by player number: the bottom player is blue, the top one
  red (both modes), so "you" keep one colour when Viewpoint flips the board.
- The Stadium sits near the left of the middle line (half a card in from the edge; in the
  vertical view right of the prize column), with the caption centred on the board and kept
  clear of it.
- The horizontal view needs a window at least 60rem wide with width/height ≥ 0.97. The
  owner's roughly square desktop window (about 0.96) is just on the vertical side.
- The timeline's pointer handling is on the bar; a hidden range input under it is the
  slider for keyboard and screen readers.
- Damage badges are neutral (text colour), so they never read as a player's colour.
- Special Energy is a ringed neutral circle; its name is in the label and the close-up.
- The Analysis tab (M6 06): setup nodes have setup goals (M6 15); the end of the
  game says "Analysis runs on your turns" like the opponent's turns (with the jump on a
  player's record). A cancelled goal says "Cancelled" with **Find odds** to run it again
  (Edit and Delete came with 07). The builder has **Cancel** when the node already has
  goals. "Unsupported cards" and the drafts count cover the turn player's whole decklist
  (what a run could draw), not only the cards a run touched. A run that fails says
  "Couldn't find the odds:" and why (the opponent has a choice, a card the engine can't run).

- The line tree (M6 09, redone in M6a 07, `replay/LineTreeView.tsx`): an action row is the
  log sentence of a record node of the line; a card whose action waits for a chance (Lillie's
  Determination's draw) shows its row under the chance step's picker, since its sentence
  depends on the group. Pickers are native selects (`aria-label` "Options", or the chance
  step's title). A line opens on its own record (the record as you knew it, cut at the goal's
  node, with the line after it), never the Study's, labelled by what was picked on its way
  ("Play Judge, then if you draw a search for Makuhita (17%)"; with nothing to pick, "The best
  line"). A class of many alike cards in a group's name reads "5 other cards"; the example
  hand names them. A tree from the reference search (no groups) names each outcome by its
  cards, and an outcome it lists without a line can't be picked.

- Goals in the Study (M6 07): a goal is stored as the builder's rows (typed parts, so Edit
  reopens it exactly) with its horizon and note; results are never stored. A code with a goal
  part or horizon this version can't read refuses to open, with a message. Goals are set on the
  main line only (a branch says so). On a branch line the Analysis tab shows "Goals are kept on
  the main line." A goal's link under "n more goals" reads "Turn: goal in words".
- Goal parts (M6 12, 13): each builder row starts with a **Part** dropdown (In hand, In play,
  Can attack, Energy attached); changing it starts the row afresh. Can attack lists the deck's Pokémon
  names that have attacks, then that name's attacks (every print's, by name). Energy attached
  offers **Any** and the types of the deck's Basic Energy, at least 1 up to the deck's
  matching Energy cards. Each part reads whole in words ("At least 1 Ultra Ball in hand and
  Riolu can attack with Accelerating Stab", "At least 2 Fire Energy on Dragapult ex").
  In play's **Where** (In play, Active, On the Bench) is left out when the card or group is
  only Stadiums. **New group** under the rows opens the odds page's group editor (shared,
  `components/GroupEditor.tsx`); the goal's groups with cards are saved with it in the Study
  (`StudyGoal.groups`), and Edit reopens them.

## Later
- Sharper close-ups would need a second, large image URL per card (CLAUDE.md allows one
  today). Check on real phones whether the scaled small image is good enough.
- Animation of moves.
