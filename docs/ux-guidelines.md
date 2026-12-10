# UX guidelines

Rules for the site's UI, mostly from the owner's feedback while using it. Read this before
UI work. Add a rule when feedback points at a pattern, not a one-off. Keep each rule short,
with the reason.

## Tables

- **One row-separation cue: faint zebra stripes, no row borders.** Separation is drawn on
  every row all the time; stripes and borders both do that job, and using both reads as
  busy. Stripes help follow long rows of numbers, on touch screens too. Stripe data rows
  only; section header rows don't count and the stripes restart after them. A rule under the
  header row is fine: it separates names from data, not row from row.
- **One focus state, in the same neutral tint as the stripe, only stronger.** Hover shows
  which numbers belong to which card. No click-to-pin highlight: it was tried and dropped
  as clutter. Mouse only
  (`@media (hover: hover)`): on touch screens a tap highlight lags the tap and adds little,
  so phones get the stripes alone. Don't colour it with the accent: keep the accent for
  links, focus rings, and meaningful highlights. Use the shared `--row-stripe` /
  `--row-hover` tokens, derived from the theme colours so they work in dark mode. Rows set
  `--row-tint` and cells paint it.
- **Tables must be readable without hover.** Touch screens have none, so never put
  information only in a hover state.
- **Label column sticks when a table scrolls sideways** (`.sticky-col`, opaque, layering the
  row tint over the page background), so the card name stays in view on a phone.
- **Header row sticks to the top of the window while the table is in view**
  (`.table-scroll.sticky-head` + `useStickyHead`). Use native `position: sticky`, never a
  script that moves the header on scroll: that lags a frame behind, so rows flash over it and
  it sits low on phones. Sticky only works if the wrapper doesn't scroll sideways, so the
  hook turns sideways scrolling on only when the table doesn't fit. Keep tables narrow
  enough to fit a 360px phone (smaller text, two-line column names) so the header sticks there.
- Numbers right-aligned with `tabular-nums` so digits line up; the label column is left-aligned,
  and so is its header (`th.label-col`). Mark it by class, never by column position: a
  positional rule leaks into other tables.
- Wide tables scroll inside `.table-scroll` instead of widening the page on mobile.

- **Column explanations go in header tooltips** (`HelpHeader`), not in a paragraph above
  the table. Each one opens on hover, keyboard focus, or tap, closes on Escape, and is read
  by screen readers. Dotted underline marks headers that have one. Never use only the native
  `title` attribute: it doesn't work on touch or keyboard. Keep must-read information
  visible, not in a tooltip.

## Card lists

- **One card order everywhere** (`sortEntries` in `web/src/deck/order.ts`, applied in
  `useDeckText`): tables, dropdowns, group checkboxes and the deck view all list cards the
  same way, so a card is always where you expect it. Pokémon, then Trainers, then Energy.
  Trainers and Energy go by count, then name. Pokémon keep each evolution line together,
  most basic stage first, and lines go by their total copies. Exported decklists and share
  links keep the user's own order.
- **Every card picker is a `CardSelect`** (`web/src/components/CardSelect.tsx`): any
  dropdown that picks one of a deck's cards or groups (a "card identifier"). It lists them
  under Pokémon / Trainer / Energy / Groups separators (native `optgroup`, empty sections
  left out) and labels same-name cards with their print. Never hand-roll a `<select>` of
  cards; extend `CardSelect` instead, so all pickers keep the same behaviour and look.

- **Print choices list the newest print first** (`CardDb.newestFirst`: set release date,
  then number), wherever you pick which print a card was. Recent prints are the likeliest.
- **Card names show the card's image** (`CardName` in `web/src/components/CardName.tsx`):
  wrap every card name in a table or list with it, so look-alike cards (several Applin) can
  be told apart. It opens on mouse hover after a short delay (instant while moving between
  names), on keyboard focus, or on tap; Escape, a tap elsewhere, or scrolling closes it. The
  preview never catches the pointer, so it doesn't block the names under it. The image is
  the card's display print (the same print everywhere). When it fails to load, the backup
  URL is tried (`useCardImage`), then the card is drawn without an image. Same-name cards also get their print
  in the label (`cardLabeler`), because tables must be readable without hover.
- **Anything that opens on hover gets the dotted underline** (help headers, card names), so
  the one cue means "more here" everywhere. Where it repeats down a whole column (card
  names), draw it fainter and go full strength on the one being pointed at, so lists don't
  look busy.

## Board views (replay, later the recorder)

- **Our own look, never a copy of PTCG Live.** Borrow layout ideas (the official playmat
  layout, a log beside the board), not their art, mat, badge shapes or colours, and never
  the official card back or Energy symbols: draw our own. It keeps the fan site clearly
  separate from the product.
- **No hover previews where cards are already pictures.** Tap or click opens a close-up;
  hover previews stay on card _names_ (log, tables).
- **No state shown by colour or rotation alone.** Rotated cards (Asleep, Paralyzed,
  Confused), player colours and highlights always come with a text label or aria label.
- **One automatic layout per window shape, no toggle.** Wide landscape gets the log as a
  column; everything else gets it behind a button.
- **Labels inside card slots are centred both ways** ("No Stadium"), so an empty slot reads
  as one tidy box. Centre on `.slot` itself, not per label, so new slot labels get it too.
- **An empty zone's slot sits exactly where its first card would.** Render the slot in the
  card's own place (same wrapper and position rule), never placed by a separate rule, so the
  two can't drift apart (the top player's empty prize slot once sat at the wrong end).
- **The board never changes size or shifts while scrubbing.** Each player's area keeps one
  size all game: rows have fixed heights in card sizes, with room reserved for the hand,
  highlight outlines and scroll bars, and labels that come and go (conditions) overlay a
  card instead of adding a line. The grey gap around the areas is even on all four sides.
  Moving between actions should change only what the action changed, or the eye chases the
  layout instead of the cards.
- **One highlight style for every card, its outline following the card's corners.** Same
  colour, width and offset on hand, piles, prizes, Stadium, Active and Bench, with the
  card's own corner radius on the outlined box, and groups (a hand strip, the prize stack)
  highlighted per card. Rows that can light up several cards keep enough gap and padding
  that outlines neither merge nor get clipped. Mixed styles read as different meanings.
- **A vertical wheel over a row that scrolls sideways scrolls the row** (the hand). A mouse
  has no sideways wheel, so otherwise the row can only be dragged by its scroll bar.
- **Scrolling inside a scroll view never scrolls anything else** (owner, 2026-11-30): at
  its end the wheel or swipe stops there instead of moving the page. Every box that scrolls
  on its own (hand, log, question panel, dialogs, card strips) has `overscroll-behavior:
contain` (`-x` for rows that only scroll sideways, so a vertical wheel over a wide table
  still scrolls the page), and the hand's wheel handler swallows the wheel at either end.
  A box whose content fits isn't a scroll view: the page scrolls as usual over it.
- **No label rows on the board; cards get the height.** The hands have no "Hand 7" label
  (the cards show it; the top strip lists them on tap). Each player's name sits in their
  area's outer corner (top left, bottom left), over the board so it takes no height. A label
  that needs a row of its own costs every card on the board some size.
- **Questions about the board are answered on the board.** One banner style at the very
  top (where the toolbar sits) for every question; when the answer is a card instance, its
  options are highlighted on the board, and anything else (a print, a prize) goes in a
  **panel in the board's place**, never a dialog, so the banner's Back / Next, the scrub
  buttons and the log column stay in reach. The banner's **Show board** / **Show question**
  switches between the two; the board outlines the card in question when it can (aria
  "in question"). Each question opens on its panel. Picking never happens on a bare tap:
  tap opens the close-up as everywhere, and the close-up has **Confirm** for options. The
  banner's **Next** stays disabled until a pick is confirmed, then is strongly highlighted,
  so it's obvious when you can move on (`docs/live-import.md`).
- **Multi-select questions toggle in the close-up, too.** "Pick one or more" (the
  opponent's prints) still never picks on a bare tap: the close-up's button reads **Add**
  or **Remove**, picked options show "Picked" in the grid, and Next enables once at least
  one is picked. Say what to pick in the player's terms, whose cards included ("Pick every
  one you saw your opponent play"), not how the importer uses the picks.
- **Reporting a problem is always one tap away while the site asks you something.** Every
  import step has **Report a problem** in the banner, and option lists have "None of these:
  report a problem", since a missing option is the moment you notice a bug. The site
  never lets you override its options instead; a wrong option list is a bug to report.
- **The centre shows a card only when the board can't.** A card the action moved is
  highlighted where it went (Ultra Ball's find in the hand, Poffin's on the Bench); only
  cards that can't be highlighted (put into a deck, looked at and put back) go in the
  caption's strip. Never the whole deck a search looked through.
- **The caption sits on an opaque pill** over the meeting of the two areas. The middle line
  gets just enough height (`--mid-h`) that the pill only grazes the Active cards' edges, not
  their tops: the rest of the height goes to the cards.
- **Question panels keep their actions at the top** (Report a problem, Back to your
  prizes), sticky, so they're in reach without scrolling past the options. The panel
  doesn't repeat the banner's question as a heading (it costs lines on a phone), only a
  step within it ("What was this prize?").
- **A close-up with options puts them beside the card** (Confirm, Make unknown), as Live
  lays out a selected card; below it only where there's no room (narrow phones).
- **Large tinted areas use opaque colours** (the tint mixed with the colour beneath), not
  transparency: Chrome can draw low-alpha backgrounds as faint uneven tiles.
- **A pile whose contents are partly known shows them in groups** (owner, 2026-11-30). The
  deck and the prizes list "Known in your deck" / "Known in your prizes" (cards the player
  knows are there) and "Not seen yet" (the unseen cards: in the deck or prizes). When only
  one group has cards, its heading is the only title. After the first deck search nothing
  is "Not seen yet": prizes a Live log never names show face down in "Known in your
  prizes", and the deck doesn't split around them: they count in "Known in your deck",
  with one line ("Includes 2 prizes the log doesn't name"), as the solver counts them
  available (owner, 2026-11-30). Known top and bottom cards come first ("Top", "Bottom"), a
  known top card shows face up on the pile. Show what the player could know, labelled as
  such; never more.
  The opponent's deck lists "In their deck or hand" and "Seen this game" instead
  (`docs/replay-viewer.md`, Knowledge). Every number is what's certain, as a plain number
  ("2", never "at least 2" or a likely guess): players read it as known for sure.
- **Only piles whose order matters say "Order not known"** (owner, 2026-11-30). A deck's
  order matters, so its groups say it, but only beside a known Top or Bottom: otherwise
  it goes without saying. A deck with nothing known says "Cards not known". Prizes never do, face up
  or down, yours or the opponent's, nor a group shown in the prize list: their order never
  matters, so the line is noise.
- **The page behind a dialog doesn't scroll** (owner, 2026-11-30): while any dialog is
  open (close-ups, pile lists, the log sheet, reports), only the dialog scrolls, and its
  scrolling doesn't chain to the page (`index.css`, `html:has(dialog[open])`). Every
  dialog uses `replay/Dialog.tsx`, the native `<dialog>`, so the rule covers new ones too.
- **A pile's card list is one size** (owner, 2026-11-30): wide on a desktop (many columns)
  and a minimum height, so it doesn't jump between a 1-card and a 40-card pile.
- **Import questions offer Skip** (owner, 2026-11-30): the first options that make a valid
  game, explained on hover, for players who don't need the game recreated exactly.
- **Support marks show with analysis, never on the plain board** (owner, 2026-11-30).
  Analysis results list "Unsupported cards" and mark them inside the line tree, and the
  board's marks show while the Analysis tab or sheet is open; a replay without analysis
  stays clean.

## Analysis and Studies

Settled with the owner on 2026-11-30; the design is `docs/replay-viewer.md`, "Analysis,
Studies and notes".

- **One way to replace what's open: Start over.** No paste or new-game buttons while a
  Study is open; they live on the start screen. Start over warns only when there's work to
  lose (goals or notes) and says how to keep it ("Copy it first to keep it").
- **Answers are about where you are.** The Analysis tab shows the current node's goals;
  the rest of the Study is a short list of jump links, and markers on the timeline and in
  the log. Never a wall of every result.
- **A form that's empty opens ready to fill.** Where there's nothing yet (no goals at
  this node), show one line saying what it's for and the form itself, not a button that
  opens it.
- **Pick cards by name when the goal is about the future.** Goals name Pokémon
  ("Dragapult ex"), never a card instance on the board: the next copy counts as much as the
  one in play.
- **Words that go without saying are left out.** The horizon is "This turn" / "Next turn",
  not "By the end of this turn"; a passive opponent gets a small line ("If your opponent
  does nothing on their turn"), not a longer label.
- **Numbers never claim more than they are.** Whole percents, with "<1%" and ">99%"; 0% and
  100% only when exact. No partial number while a search runs: show the seconds so far, the
  estimated time left and Cancel instead (M6b 43: "Finding odds… 12s · about 20 s left").
  The estimate is rounded and appears only once it means something; never a progress bar or
  a percent done, since the share behind it is rough.
- **The answer is the best line found, said once** (owner, 2026-12-03, M6a; 2026-12-04: the
  label above the number, and "With your choices: n%" under it, the odds of playing the
  options picked in the line tree, every draw weighted by its chance; looking at another draw
  group never changes it). A plain percentage labelled "Best line porytools found", never "At least" or "About"; then
  a muted "1 line couldn't be checked: the odds may be low" when lines were skipped (M6a 18:
  no details on the page, they go in the report), the outs and "Not considered" (cards no
  rule plays). "Too big for now" is that
  alone: the widest draw is in the report only (owner, 2026-12-10). Every answer, and "Too big for now",
  has **Report issue** (owner, 2026-12-04; set apart by a rule and space): a box ("Please
  fill in what lines of play are missing, or what looks wrong") and text to copy and send. Words:
  goal, line, odds; never solver, rule, sample(d) or called.
- **A number from fewer lines says so** (#103): the thinning option ("All thinning", "No
  thinning searches", "No thinning") is a dropdown in the goal builder, above Find odds and
  starting at "No thinning" (an edited goal at its own level), and on each goal card, under its
  horizon, where changing it reruns the goal, also while it runs. Below "All thinning" a muted line under the odds names the level
  ("No thinning searches", "No thinning"), so a lower number is never silent; "All thinning" shows no line.
- **A 0% the analysis can explain says why, in one line** (M6b 12): when a piece of the goal
  has no way left this turn, a plain line under the number names it in the player's terms
  ("No way to get 2 more Energy onto Mega Lucario ex this turn"). Only for that reason: a 0%
  with no such fact gets no line, never a guessed one.
- **What this version can't answer is "Not available yet", never an error** (M6b 12): the
  builder offers every part, and a goal the analysis doesn't cover yet says so in muted text,
  with no Report issue, rather than a red "Couldn't find the odds".
- **Long running work never blocks the page.** It runs in workers, queues ("Waiting"),
  survives moving to another node, and can be cancelled. Saved work (a Study) reruns only
  what you look at.
- **A line tree shows one line at a time; choices and draws are pickers, never nesting**
  (owner, 2026-12-03, M6a; nesting doesn't fit a phone). Rows run top to bottom, one action
  each in its log sentence, never an engine command. A decision with options is a picker
  showing the option and its odds; a chance step is a picker over its draw groups, named by
  their outs, each with its chance and odds after; the groups with no way are one entry, "No
  way to the goal", which ends the line. Pickers are native selects, full width, so they fit
  a phone. Picking another rewrites the rows below.
- **A picker comes after the play it belongs to** (owner, 2026-12-04): the row of the card
  played is above the picker over what it drew (Lillie's Determination), and above the
  options that answer its choice (what Meowth ex's Last-Ditch Catch takes), never below.
- **Your plays and what chance gave look different** (owner, 2026-12-04): a picker of options
  is a choice of how to play ("Your play": solid, accent border); a picker of draw groups is
  for looking at what could happen ("If you draw": dashed, muted). Each has its words over
  it, never only an accessible name.
- **Options at one step never read alike** (owner, 2026-12-08, #69): options that would
  read the same ("Retreat into Mega Lucario ex" for either of two on the Bench) collapse
  into the one with the best odds. When their odds differ, the kept one names its target
  ("Retreat into Mega Lucario ex (Bench 2)", "Attach Basic Fighting Energy to Riolu
  (Active)") so the player knows which copy is best; equal, it keeps the plain label. A lone
  option is no option: the step is just the line's next play.
- **A choice is grouped with what only it does** (owner, 2026-12-04): the rows made only
  because an option is picked sit with its picker, marked as one group, and a gap follows
  before the rows every option leads to, so it is plain which plays are part of the choice.
- **An example marks the cards that matter** (owner, 2026-12-04): an example hand or list
  shows the cards its group is named for in a muted orange; the rest stay plain.
- **A list's bullet sits by the first line of its item** (owner, 2026-12-04): a button or
  inline-block in a list item is aligned to the top, so a label that wraps keeps its bullet
  at the top.
- **A timeline marker sits on its node** (owner, 2026-12-04): never offset to dodge another
  marker (that reads as the next node); two at one node stack vertically.
- **Secondary lists start collapsed, one line each** (owner, 2026-12-04): under a number,
  lists that support it (the outs, Not considered, card support) are each a `<details>` line
  with a count in its summary ("Outs (5, 1 unsupported)"; opened, the outs are one list
  whether in the deck, the hand or play, each named once, owner 2026-12-04), so the number and the line tree
  stay near the top. It opens on the best option and, at each chance step, the
  likeliest group that can still reach the goal.
- **Looking at a line never changes the Study.** Lines open as temporary branches with
  **Back to the main line**; only goals and notes are kept, and only on the main line.
- **The replay view never sends you to another page's tool.** The odds page links into
  `/replay` ("Odds from here"), not the other way.

## General

- **Buttons are the same height as dropdowns and text boxes** (same vertical padding and
  border, and `line-height: normal`, which Firefox forces on dropdowns and text boxes), so a
  row of controls lines up instead of looking ragged.
- **Grids of options keep rows as equal as possible, with a short last row centred**
  (`useBalancedGrid`): 7 options go 4 + 3, never 5 + 2, even when the cards shrink to fit
  the height and more would fit across. The prize question is always 3×2 or 2×3 (never one
  row of 6), whichever gives the bigger cards on that screen; other grids may use any even
  shape. A ragged last row hanging off the left looks unfinished.
- **Labels start with a capital letter**, including short status labels under a card
  ("Taken", "Filled in", "Unknown"). Running text after a "·" is still a label.
- **Dropdowns have room round their arrow:** our own arrow, inset from the right edge as far
  as the text is from the left (Chrome's native one sits nearly on the edge).
- **Text boxes show an example of what goes in them** as placeholder text (a decklist's
  first lines, the start of a log or record), so an empty box says what it wants.
- **One filled accent button per task, for the action it's waiting on** (`button.primary`:
  Import, Open, Confirm, Next once it can be pressed). Everything else stays a plain button,
  so the next step stands out.
- Every new colour must work in both light and dark mode: use or derive from the `:root`
  tokens, never hardcode a one-theme colour.
- Accessibility basics are enforced by the `jsx-a11y` lint rules (labels, alt text,
  keyboard access). Fix them; don't disable them.
- **Icons are inline SVG, never emoji or symbol characters** (`replay/Icons.tsx`). Characters
  like ⏭ or ▶ draw from each device's fonts, and iOS turns some into colour emoji, so the
  same button looks different per device. SVG in `currentColor` looks the same everywhere.
- **Icon-only buttons show their name on hover and keyboard focus, plus the keyboard
  shortcut (muted) if there is one** (`replay/ScrubButton.tsx`). Icons alone don't say
  what they do, and the tip teaches the shortcuts. Hover only on mouse screens, since a
  tap would leave it stuck open; screen readers get `aria-label` and `aria-keyshortcuts`.
- **A page loads only what it shows** (owner, 2026-11-29). The replay viewer doesn't load
  card support (`card-support.json`) until analysis needs it, and the image
  prefetch fetches the pokemontcg.io backup only after the TCGdex image fails. Users don't
  download what they won't see, and a missing extra file never breaks a page that doesn't
  need it.
- **What a click or key needs is ready when the page shows: a layout effect, never a
  passive one.** Listeners, refs a listener reads (`useLatest`), and any `replace` of the
  address go in `useLayoutEffect`. A passive `useEffect` runs a moment after the page
  shows, so a fast click or key (and every test) can land first: the key does nothing, or
  the late `replace` undoes a navigation. Fix the effect; don't add waits or retries to
  tests to hide it.
