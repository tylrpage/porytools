# 04: New from a decklist: the node 0 board

**Blocked by:** 02 Whatever is open in /replay is a Study

**What to build:** setup odds start here: **New from a decklist** on the start screen makes
a Study whose record is node 0 of a new game from your view (01's new game from your view,
through the WASM). Spec: `docs/replay-viewer.md`, "Getting in and out" and "The node 0
board"; `docs/solver.md`, "One flow".

- A decklist box, filled in from the deck last typed on the deck and odds pages, and
  **Open**. A list the parser can't read says why, as on the deck page.
- The node 0 board: your 60-card deck on its pile, empty mats, the opponent's area only
  their name ("Opponent"). The log has one entry, "New game from your decklist", under
  Setup; the timeline is a single point and the scrub buttons are disabled.
- The odds page links here: **Odds from here** opens New from a decklist with its deck
  filled in, through Start over's confirm when a Study is open. The replay view never links
  to the odds page.

**Seams:**
- Rust / WASM: decklist → a node 0 record from your view that passes `check`.
- Replay page: the start screen option and the node 0 board.

**Acceptance criteria:**

- [ ] A real decklist opens as a node 0 Study with the board, log and timeline above.
- [ ] The box is filled in from the deck last typed on the deck or odds page.
- [ ] The odds page's Odds from here opens it with that deck; with a Study open, Start
      over's confirm comes first when it has goals or notes.
- [ ] Copy Study → paste gives back the node 0 Study.
