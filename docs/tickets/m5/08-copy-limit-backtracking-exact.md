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

## Status: parked (2026-11-30, owner)

Tried and parked: the approach above doesn't work as a contained change. What landed: the
search's backtracking step moved out of `first_fit` into `Backtrack::next` (`mod.rs`), with
today's behaviour, and a new seam agreed with the owner: that step tested on made-up choice
points (`mod.rs` tests). Every real log's import output is byte-identical to before. Two
holes are known and documented below; neither shows up in any of the 24 real logs. Pick this
up again with approach A (below) or a new idea.

### How the search works today

`first_fit` runs passes over the log. A pass that hits a contradiction backtracks to the
last choice past the prefix with an untried option. A 4-copy contradiction for name N
(`build::check_copies`) instead goes back to the last such choice whose `Point.names`
contains N (choices whose options hold different texts of N at the moment the choice is
made), skipping the others. On alakazam-mirror that's what settles the opponent's mulligan
Alakazam: with TWM-82 fixed, the contradiction at line 250 blames Alakazam, every Alakazam
choice after the mulligan is already on its last option, so nothing can help and TWM-82 is
ruled out at once.

### Hole 1: a choice that isn't "about" N can still change the N count

`Point.names` looks at the options *when the choice is made*. A choice can put an N card
onto one option (so the options don't differ in N yet), and a later step can then move a
whole Pokémon into the deck, picked by something other than N:

- Two Kadabra, the same text, one with an Energy. Choice c: "Which Kadabra evolved into
  Alakazam?" Its options differ in the Energy, so `names` = {the Energy's name}, not
  Alakazam.
- Later an effect shuffles "the Pokémon with X" (X being the Energy, a Tool, or the one in
  the Active Spot) and all its cards into the deck, with no choice, because only one fits.
  Whether the Alakazam goes with it depends on c.
- If the pass keeps the Alakazam in play and later counts five, the shortcut skips c. But
  c's other option would have shuffled the Alakazam away, and the game might fit.

The same goes for anything that moves a whole Pokémon into the hand or the deck, picked by
something other than the N card: only reaching the pool (the deck's unordered part) lowers
the count (`fold::end_into_pool`). Hard to hit in practice: most later picks between those
Pokémon are choices themselves, and once the Pokémon differ in N, their `names` contain N.
The only way through is a later pick that has exactly one candidate, made by position or by
some other card.

### Hole 2: only the last failure's blame counts

When every option of a choice j has failed, `Backtrack::next` goes on using only the *last*
failure's blame. Say j's first option failed on an ordinary contradiction that depends on an
earlier choice s, and j's last option failed on a 4-copy contradiction for N. The search
then jumps to an N choice before s, and never tries s's other options with j's first option.
The real game can be among those. The standard fix is conflict-directed backjumping: each
choice gathers the blame of every failure that came back to it, and once it runs out of
options it continues with that gathered blame. That fix is the ignored test
`a_choice_out_of_options_answers_for_every_failure_under_it`, and the code is ~20 lines (the
`Backtrack` docs say where).

**Why it isn't landed:** ordinary contradictions blame every choice. On alakazam-mirror,
TWM-82 at line 250 fails with "Opponent had no Alakazam in play that could use Psychic Draw".
With the fix, that blame-everything failure is gathered at the line-250 Alakazam choice, so
once it runs out of options the search backs up through every choice: it runs out of passes
and the mulligan question comes back (tried: `their_mulligan_alakazam_is_one_of_the_four_they_played`
fails after 200 s). Fixing hole 2 alone gives option C's result on that log.

### What was tried

The ticket's approach in its simplest form: every card carries the set of choice points that
touched it (the choices made in the same log entry, and the choice sets of the cards it
moved with or onto), and a 4-copy contradiction blames the sets of the copies counted at the
moments of the most copies. On alakazam-mirror it blamed **22 of the 25** choices before
line 250, nearly every "Which Dunsparce was it?" among them. A print choice made in an entry
taints every card that entry moves, and the sets keep merging after that. Backtracking over
that blame is the full search.

### Why the full fix is big

- **Reads, not just writes.** To be sound, a card's set must include what the importer
  *looked at* to pick it ("the Pokémon with the Tool" depends on where the Tool is), not just
  the choices that moved it. `build.rs` doesn't record what it looks at: each place it picks
  a card (by name, by position, the only candidate, the first match in the discard pile, the
  user of an effect) would need annotating with what it read. That's about 40 direct state
  reads plus the helpers in 3,100 lines.
- **Precision needs separate kinds of dependency**, or it blames everything as above: a
  print choice changes only that card's text, not where it is; moving between zones the
  count ignores (in play to discard) doesn't change the count; only reaching the pool does.
  So it needs at least: text (the print choices for the card), where it is (choices and
  reads that decided its zone and its Pokémon), and presence (at each removal to the pool,
  which cards could have been removed instead).
- **Ordinary contradictions need precise blame too.** With hole 2 fixed, one wrongly blamed
  choice that is still open lets ordinary contradictions (which blame everything) drag the
  search back through every choice. So the checks need blame from what they read: "no
  Alakazam that could use Psychic Draw" reads the Alakazam in play and their texts. That
  means a blame for each contradiction kind (there are well over 100 `contra(` sites).

### Ways forward

- **A. Full information-flow tracking**, as above: annotate every pick and every check in
  `build.rs` with what it read; per-card text / place / presence dependencies;
  conflict-directed backjumping (hole 2's fix). Correct by construction if every read is
  annotated. Days of work, and how much it prunes is unknown until it's built. Agree the
  seams first: it touches every pick in the importer.
- **B'. Extend the name rule to the checks that stall alakazam-mirror**, then land hole 2's
  fix: blame Names{N} for "N has no attack or Ability called …" and "no N in play that could
  use …". That's as argued (not proven) as today's 4-copy rule, so it closes hole 2 but not
  hole 1. Check that every real log comes out the same.
- **C. Never let a 4-copy contradiction rule an option out** (always sound): rejected by
  the owner on 2026-11-30, because alakazam-mirror would ask about the mulligan Alakazam
  again, and picking TWM-82 would then stop the import as not fitting.
- Something else: a bound on copies that doesn't depend on where cards are (then the name
  rule would be exact), or checking a skip by symmetry between the options. Neither was
  worked out.
