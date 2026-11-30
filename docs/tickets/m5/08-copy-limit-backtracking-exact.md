# 08: The 4-copy backtracking goes back to exactly the choices that touched those copies

**Blocked by:** none (added 2026-11-30 with the owner)

**What to build:** when the import finds a fifth copy of a name, it backtracks only to the
choices "about" that name (`Point.names`: a print of that name, or Pokémon in play whose
stacks and attachments hold different texts of it), skipping the choices in between
(`solver/src/import/mod.rs`, `first_fit`; `docs/live-import.md`, Clues). That skip is
argued, not proven. A choice that looks unrelated when it's made can still decide later
where a copy goes: which of two identical Kadabra got a Tool, when an effect later shuffles
"the Kadabra with the Tool" (with an Alakazam on it) into the deck. The shortcut skips that
choice, so the search can wrongly conclude that nothing fits, and a legal option drops out
of a question. The owner can then no longer record the real game.

Make the shortcut correct by construction: while a pass runs, track which choice points
affected each card (its print, its identity among copies, the zone it went to), and when the
copy limit is broken, backtrack only to the choices that affected the copies of that name
counted at the contradiction. A plain full search is not an option: on alakazam-mirror it
needs millions of passes to find the fit and can't rule an option out at all (tried,
2026-11-30).

**Seams:**
- Importer: real Live log → record and questions. Unchanged on every real log (same
  records, same questions and options).
- Importer: a hand-made log where an unrelated-looking choice decides which copy goes into a
  hidden zone, such as the Tool and Kadabra case above. The legal option stays in its
  question, and the import finds the fit.

**Acceptance criteria:**

- [ ] The hand-made case keeps the legal option, where today's shortcut drops it.
- [ ] alakazam-mirror still settles the mulligan Alakazam as MEG-56 without asking, at
      about today's speed.
- [ ] `docs/live-import.md` states the rule and why it's correct, in place of "argued, not
      proven".
