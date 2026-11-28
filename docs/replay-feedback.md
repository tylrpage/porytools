# Replay viewer feedback (intake)

Rough intake for the owner's review of the visual replay viewer (`/replay`). One line of
feedback per item, the cause found, and status. Patterns go into `docs/ux-guidelines.md`
when fixed. Delete items once done and the owner has checked them; delete the file when empty.

## Round 1 (2026-11-24)

1. ☑ **Horizontal view in a half-screen window.** A half-screen window (about 1092×1114 CSS
   px, a touch taller than wide) gets the vertical view; widening it slightly gives the
   horizontal one. Cause: `WIDE` in `replay/hooks.ts` needs aspect ≥ 1/1. Relax to ~4/5,
   keep `min-width: 60rem`; update `docs/replay-viewer.md`.
2. ☑ **Centre text in empty slots** ("No Stadium" and similar zone labels). Cause: `.slot`
   sets `display: block`, overriding `.stadium-empty`'s flex centring. Fixed on `.slot`
   itself, so every slot label is centred. Guideline added.
3. ☑ **Both Active Spots line up horizontally.** Cause: the mirrored grids have different
   column widths (prizes fixed, deck/discard `auto`), ~25px apart. Both mats now use the
   same fixed columns (prizes 1.25 cards, piles 1.25 cards, or 2.25 on both sides when
   either player has a Lost Zone). Measured: Active centres 421.1 / 445.9 → 357.8 / 357.8.
4. ☑ **Both players' prizes on the left.** The top side stays mirrored otherwise (Active
   nearest the middle line).
5. ☑ **Prize stack straight down**, no sideways offset (`.fan-card` left offset).
6. ☑ **Stray lighter blocks on the bottom (blue) side in actions 0–3**, gone at action 4.
   Reproduced in Chrome (1229×1304). Cause: Chrome draws the areas' low-alpha tint
   (`color-mix(… 5%, transparent)`) unevenly across paint tiles. The tints are now opaque,
   mixed with the board colour; the blocks are gone. Guideline added.
7. ☑ **Turn buttons take the ⏮/⏭ icons; drop the first/last-action buttons.** Leaves
   previous turn, previous action, next action, next turn. Home/End keys stay.
8. ☑ **Centre the hands horizontally** (bottom hand and top hand strip). The count stays at
   the left and the cards are centred on the row; a hand too wide for that moves right to
   clear the count, then scrolls.
9. ☑ **Player areas keep one size all game, with even padding.** Areas size to content and
   the board centres them, so the bottom area grows from 347 to 472px when the hand arrives
   and highlight outlines nudge sizes. Now every row has a fixed height in card sizes (hand
   row with room for outlines and a scroll bar, hand strip, mat rows, middle line), the
   areas share the leftover height, and Special Conditions sit over the card instead of
   under it. Measured (1092×1000 horizontal; 390×844 vertical): area heights identical at
   actions 0, 3, 4, 20, 30, 45 and in the solver sample; grey gap equal on all four sides
   (6.2px; was 134 top/bottom vs 8 sides at action 0). A caption longer than the middle line
   now spills over the areas instead of resizing them. Guideline added.

## Round 2 (2026-11-25)

1. ☑ **Less empty room on the middle line.** Shorten it; the Stadium may overlap both
   player areas. Move the Stadium right so it clears the prizes (or move prizes outward,
   see 2), but leave room for the centred caption. Done: the middle line is one caption line
   (2rem; was 0.75 card + 1.5rem), the height going to bigger cards. The Stadium is centred
   on it, reaching into both areas, 0.4 card further right than before; both prize stacks
   start clear of it (~9–11px), and the caption keeps clear of it on both sides. Left as is:
   a caption with a strip of seen cards (e.g. "Reveal starting Pokémon") is taller than the
   line and, when there's no spare height, covers ~15px of each Active card for that action.
2. ☑ **Hand labels centred above each hand, from each player's view.** The opponent's
   "Opponent · Hand N" style is right; the bottom player's "You · Hand N" matches its style
   and goes at the bottom left (its own top-left, mirrored). Frees room so prizes can move
   outward from the middle and the Stadium can move a little right. Done: both labels are
   one plain line on their own row on the hand's outer side (above the top strip, below the
   bottom hand), at the left, with the cards centred under/over it. Read "centred" as the
   cards; the label stays left as asked. The bottom label still opens the hand list.
3. ☑ **Wheel over the hand scrolls the hand, not the page.** A vertical wheel over a hand
   that overflows scrolls it sideways; at either end the page scrolls as usual (so the
   footer stays reachable on a tall page). Sideways trackpad scrolling unchanged. The
   opponent's strip clips rather than scrolls, so it has nothing to scroll.
4. ☑ **Per-player mat sits lower (from that player's view)**, hand excepted: the mat is
   tight against the area's outer edge with a big gap to the hand. Margins about equal.
   Done: spare height is split evenly either side of the mat. Measured edge-to-mat /
   mat-to-hand: 22.4 / 22.4px (390×844), 56.3 / 56.3 (480×1000), 12.9 / 12.9 (1229×1304),
   10.2 / 10.2 (1092×1000 horizontal), same on both sides and at every action.
5. ☑ **New card back (still a placeholder):** stripes kept but subtler and fewer/wider; the
   centre O becomes a lowercase "p" in the header logo's font. Done: two greys 30% / 35%
   text-on-surface (was 30% / 42%), bands 8% of the card's diagonal (about six pairs per
   card), and a bold system-font "p" (the logo is the body font at weight 700) sized in
   container units, so a hand-strip back, a deck and the close-up all look alike. Derived
   from the theme tokens; checked in light and dark.
6. ☑ **Scrub buttons explain themselves on hover:** what they do plus the keyboard shortcut,
   the shortcut in muted text.
7. ☑ **Highlights on the opponent's hand strip cards** don't reach the card's left side and
   the corner radius doesn't match the card. Cause: the strip's cards were 2px apart, so
   each card's outline ran over its neighbour's edge and they merged, and the radius was a
   fixed 6px on a ~45px card. Now the cards are 8px apart (padding 4px for the clipping
   strip), with the shared style from 8. The strip as a whole no longer gets an outline
   too; its changed cards do (it's still in the strip's aria label).
8. ☑ **One highlight style everywhere:** hand, deck and discard highlights have sharp
   corners unlike the Active/Bench ones. Every outline around a card matches its radius.
   Cause: those are buttons, and `.board button { border-radius: 0 }` beat `.hit`'s
   radius. Now one rule: 3px accent outline, 1px offset, on a card-sized box with the
   card's own radius (5% / 3.6%), which the outline follows concentrically. Applies to
   hand, hand strip, deck, discard, Lost Zone, Stadium, seen strip, Active/Bench, and
   prizes, which now highlight per card instead of outlining the whole column. Rows where
   several cards can light up together keep at least 8px between cards (hand, strip, seen
   strip, Legendary Stadium pair), so outlines never touch. Checked at actions 3, 4, 5, 7,
   9, 11, 15, 23, 24 and 25, and over all 53 actions at 390×844 that no outline is clipped
   (except hand cards scrolled out of view) and no area changes size. Left as is: Bench
   gaps (0.12 card) are under 8px on phones, so two adjacent highlighted Bench Pokémon can
   touch there.
9. ☑ **Horizontal threshold at the owner's window.** Their current window should just be
   vertical. Measured 1237×1248 with Chrome's "debugging this browser" banner, which takes
   about 40px of height, so ~1237×1285 (ratio ~0.96) without it. Threshold set to 0.97.

## Round 3 (2026-11-25)

1. ☑ **Card back "p" placed by its loop:** the bowl of the "p" sits at the card's centre
   (not the glyph box). Back a little darker overall. Done: the "p" is centred by its bowl
   with `text-box: trim-both ex alphabetic` (the box becomes x-height to baseline, i.e. the
   bowl), plus a 0.01em nudge left; browsers without `text-box` (Firefox) get an offset
   measured on Segoe UI bold. Measured at 1229×1304: bowl centre within 0.1px of the card's
   centre both ways (it was ~5px low). Stripes 38% / 43% text-on-surface in light mode (was
   30% / 35%) and 23% / 28% in dark mode, where less of the light text colour is darker.
2. ☑ **More room for the Stadium.** Vertical view: Stadium closer to the horizontal centre,
   with clear room from the prizes. Horizontal view: prizes move a little further from the
   middle line (vertically) so the Stadium card can be bigger. Done: vertical, the Stadium
   (still ¾ card) sits right of the prize column, 6px clear of the prize count and 10px of
   the column, and the stacks also stay ~21px (390×844), ~55px (480×1000) or ~11px
   (1229×1304) clear vertically. Horizontal, the Stadium is a full card wide (was ¾) and the
   prize stacks start further from the middle line to match, ~8px clear. The caption keeps
   8px from the Stadium; it reserves room for one Stadium card, or two when a Legendary
   Stadium is in play (so it narrows only then). Cost: on a 390px phone the caption pill is
   128px wide (was 140), so "You: Play Festival Grounds" wraps to three lines over the areas.
   Area sizes and Active alignment unchanged over every action of both samples at 390×844,
   480×1000, 1229×1304, 1092×1000 and 1600×1000.
3. ☑ **Hand count centred on the hand's outer side, apart from the name.** The name stays
   in its corner ("You" bottom-left, "Opponent" top-left); "Hand N" is centred below the
   hand from that player's view (bottom player: under the hand; top player: above the
   strip). Done: the label row is a three-column grid, the name at the left and "Hand N" in
   the middle column, centred on the area and the cards (0px off at every size). The bottom
   "Hand N" is the button that opens the list (same accessible name); the top one is part
   of the strip's button as before.
4. ☑ **No seen-card strip for "Reveal starting Pokémon".** The starters are on the board
   already, and the strip overlapped the Active Spots at every game start. Other uses of
   the seen strip stay for now (to be revisited). Done in `replay/steps.ts` by action kind
   (`revealStart`); the revealed starter stays highlighted on the board. Neither sample has
   another seen strip now, so the page test checks its absence there instead.

Noted, not a task: the deck isn't highlighted when cards are drawn or set out as prizes;
fine for now (owner, 2026-11-25).

## Round 4 (2026-11-25, iOS Safari)

1. ☑ **Caption text too big on phones.** The centre action text looks right on desktop but
   on the phone is much bigger than other text on screen. Make it smaller so more fits on a
   line. Likely cause: iOS text autosizing (no `text-size-adjust` was set). Fix: turned off
   site-wide in `index.css`, and the caption is 0.7rem on screens under 40rem (owner: 0.8rem still a little big; a
   little bigger than "No Stadium" is right). Desktop stays 0.9rem.
2. ☑ **Stadium outline cut off on the right** (iOS Safari only; Firefox iOS is fine). Not
   reproduced here (no WebKit on the PC). Guess: Safari clipping an outline inside the
   transformed `.stadium` box. Fix tried: the Stadium is centred on the middle line by flex
   instead of `translateY(-50%)`. Owner checked on the phone.
3. ☑ **Opponent's hand area too narrow;** it cuts off the cards.
4. ☑ **Your hand isn't centred;** it starts at the left and fills to the right.
   Likely cause of 3 and 4: Safari takes a flex item's intrinsic width from its content (the
   card image or back), not from `flex-basis`, so the shrink-to-fit rows came out too narrow
   (backs, no width of their own) or too wide (images, at their own pixel width, so the row
   filled the area from the left). Fix: the hand and strip cards get an explicit `width`.
5. ☑ **Opponent's prizes grow the wrong way** (desktop and iOS). Their board is mirrored,
   so their prize zone starts towards the middle line and grows upwards (on screen); today
   it starts at the top. Fix: the top player's stack is laid out from the bottom of its
   column (`bottom` instead of `top`). Follow-up: what the owner saw at the start was the
   empty prize slot, still at the top of the column. The slot is now rendered as the first
   prize (same wrapper, same position rule), so it can't drift from the cards; the other
   zones' slots already were. Guideline added. Measured at 440×956 and 1600×1000: both zones' edges and stacks the same distance
   from the middle line.
6. ☑ **Turn-jump buttons as vector icons.** Replace the previous/next turn emoji with an
   SVG (two arrows and a vertical line), so it looks the same on every device. Fix: all four
   playback buttons use `replay/Icons.tsx` (the ◀ ▶ characters can turn into emoji on iOS
   too). Guideline added.
7. ☑ **Prize count on the zone's top-right corner from each player's view** (added in the
   follow-up), so the two mirror each other: by the middle line for both. It sits inside the
   zone rather than hanging over the edge like other counts, keeping 8px from the full-size
   Stadium in the horizontal view (4px would leave the Stadium's highlight touching it).
8. ☑ **Prize stack shrinks as prizes are taken** (desktop and iOS). The stack spread its
   cards over the whole column whatever the count, so it kept its length. Now the cards keep
   a full stack's spacing (six), so the stack grows as prizes are set out and loses its far
   end ("top" card) as they're taken. Measured at 440×956: opponent on 4 prizes, stack
   282–391px (was 254–391 with 6), still starting by the middle line.

## Round 5 (2026-11-27, Chrome, the import flow)

1. ☑ **Half-width window: the footer disclaimer sits inside the Game record zone.** Cause: the
   replay page is fixed to the window's height, so stacked zones overflowed under the
   footer (reproduced at 700×900). With nothing open the page now grows past the window.
   Also the dev-only sample names made the Sample dropdown wider than its zone; capped.
2. ☑ **Placeholder text** in the "Your decklist" and Game record boxes. Guideline added.
3. ☑ **Dropdown arrows hug the right edge** (site-wide): give the arrow room (padding is
   the word: space inside the box). Our own arrow now, 0.55rem in from the edge, in the
   muted colour (both themes). Guideline added.
4. ☑ **Remove "Open a log file" / "Open a record file".**
5. ☑ **Prize cards in a 3×2 or 2×3 grid**, whichever fits the screen. Guideline: option
   grids keep rows as equal as possible, with a short last row centred. Done for every option
   dialog (`useBalancedGrid`): picks the row count giving the biggest cards that fit the
   window, then spreads the options evenly over those rows.
6. ☑ **Prize wording:** "…it narrows later questions and makes analysis more accurate."
7. ☑ **Prize options sorted by how likely each is to be prized**, ties broken by the odds
   page's card order (the same function, so changes there carry over). Done: most unseen
   copies first (list count minus copies the game's end knows), ties by `sortEntries`
   (`web/src/replay/prizeOrder.ts`).
8. ☑ **Prize question last** (owner, 2026-11-27): after the other questions, so their answers
   and the whole log narrow and order its options, and the "which prize was it?" question
   goes away (you fill prizes knowing what you took). The board shows the whole game.
   Done: a filled-in prize is never the one taken; the session has a `stage` (old saves
   migrate); the prize question is computed only on its step, with every answer fixed.
9. ☑ **Choice dialogs: Report a problem / Back at the top**, not under a long list. A bar
   that stays at the top while the list scrolls. Guideline added.
10. ☑ **Close-up with Confirm: options to the right of the card** (as Live does with a
    selected card); below it where there's no room (under 36rem wide). Guideline added.
11. ☑ **"Taken", "Filled in" capitalised.** Guideline: labels start with a capital. They
    sit on their own line under the name now.
12. ☑ **Hide replaces ✕ on question dialogs** (✕ reads as skipping). They did the same
    thing; now one Hide in the top bar. Close-ups keep ✕.
13. ☑ **Deck searches show the whole deck in the centre.** Never; show a card in the centre
    only when it can't be highlighted on the board (it went to the deck): Ultra Ball (to
    hand) and Buddy-Buddy Poffin (to Bench) show nothing there. Cause: the search's
    `lookAtDeck` (with contents once all prizes are known) went into the strip. Now it
    never does, and known cards put into a deck do. Note: Night Stretcher puts its card
    into the hand, so it's highlighted there; Super Rod-style cards (into the deck) show in
    the centre. A whole hand shuffled in (your Judge) would show all of it. Guideline added.
14. ☑ **Drop the "inferred" text from the UI.**
15. ☑ **Bigger cards: player areas closer together**, a thinner middle; the caption may
    overlap the Active cards a little, on an opaque background. The middle line takes no
    height now: the areas are one gap apart, as at the board's edges, and the caption pill
    (already opaque) sits over the join. The 2rem goes to the cards. Guideline added.
16. ☑ **Don't prefill the Deck page's saved list into "Your decklist".**
17. ☑ **The Lucario sample import freezes the page.** Run it off the main thread, show it's
    loading, profile and speed it up. Found: natively `import` takes 0.4s but
    `prize_question` 16.6s on that log. Cause: the search re-read the whole log for each of
    its thousands of passes (about 20,000 for that prize question with nothing answered,
    mostly trying the opponent's Charcadet prints against a prize that can't fit), and each
    pass was slow (a set built after every action to check consistency, card text lowercased
    on every clue check). Now a pass picks up from where its picks change, with the same
    results (`docs/live-import.md`, Implementation). Times on the Lucario log, native / WASM
    in Node: first import 0.39s / 0.42s → 0.05s / 0.07s; later steps 9–17ms → 3–5ms; the
    prize question as now asked (all answered) 39ms / 47ms → 19ms / 26ms; with nothing
    answered 16.2s / 19.1s → 1.1s / 1.5s. The import runs in a Web Worker, shows "Importing
    the game…", and runs again only when its input changes.
18. ☑ **Repeated "Which Charcadet was it?"** (4 questions × 5 prints on the Lucario log):
    ask once up front which prints the opponent played, which settles most of them. Decided
    (owner, 2026-11-27): once per name with several prints, "Which Charcadet prints did the
    opponent play?" (one or more). One pick settles every copy; with several, per-copy
    questions remain only where the log can't tell, offering just the picked prints.
    Done: `ImportResult.prints` / `ImportInput.played`, a multi-select dialog (the close-up's
    Add / Remove); on the Lucario log 4 Charcadet questions become 1 (picking one print).
    Guideline added.

## Round 6 (2026-11-27, follow-ups to round 5)

1. ☑ **No hand in the centre for Judge:** you saw those cards at the previous action. Cards
   put into a deck show in the centre only if they weren't face up on the board just before
   (hand, in play); cards from a pile (discard: only its top shows) still do.
2. ☑ **Prints picks checked as you tap** (answer to round 5's question 1). The page imports
   with the picks in the background (the next step's import); if the game doesn't fit, Next
   stays off and the dialog says so.
3. ☑ **"Pick every one you saw" means "only these"** (owner: yes). Documented.
4. ☑ **No unseen count on prize options** (owner: no). Unchanged.
5. ☑ **Print options newest first**, in the prints question and per-copy print questions.
   Guideline added.
6. ☑ **Off-board questions replace the board, not a dialog.** The options (prints, the
   prize question) take the board's place, so the banner's Back / Next and the log column
   stay in reach; the banner's **Show board** / **Show question** switches, and the board
   outlines the card in question at the question (its deck if it's drawn or searched,
   your prizes for the prize question). This also fixes the dialog flashing open on the old
   question when going Back with it hidden: each question now opens on its panel when it
   mounts, instead of the old step being told to reopen while the new import ran.
   Guideline changed.

