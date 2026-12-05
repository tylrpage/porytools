# 01: The solver reads each effect kind in one place

**Blocked by:** none

**Why:** the solver's speed-ups and line rules read the card files' effects through about 25
exhaustive `match`es on `Effect` (and a few on `Condition` and `Trigger`) across 7 files. A new
DSL word that adds a variant needs a hand-written answer in every one, each read in context.
Adding ~10 words (2026-12-04) spent most of its tokens there. Words will keep coming.

**What to build:** one function that says, for each effect kind, the facts the solver reads,
for example `Effect::facts(&self) -> EffectFacts` (name and home settled when built: next to
`Effect` in `engine/effect.rs`, or `solver/effect_facts.rs`). Every reader below then asks the
facts instead of matching the variant. A new variant needs one arm there, plus its engine run;
a new kind no reader knows gets the conservative answer for each fact by default, and stays
out of the line rules (`classified: false`) until a rule reads it.

The facts are what the readers ask today (sites as of 603e2ae):
- `solver/reach.rs`: `names_read_in_play` (conditions read; filters read on Pokémon in play),
  `Returns::read` (takes from the discard pile; takes from play), `hand_shufflers` (a trigger
  other than benched from the hand), `shuffles_hand_effect` (shuffles the hand in or reads its
  size), `attach_most` (most Energy attached), `fills_deck`, `takes_from_play`, `moves_cards`,
  `effect_brings` (which cards it can bring to the hand; draws or puts Pokémon into play).
- `solver/inert.rs`: `harmless_effect`, `takes_back`, `read` (search and discard filters;
  puts Pokémon into play or evolves from the hand).
- `solver/outs.rs`: `takes_back(card)`, `Finds::effect` (search, recovery or draw out),
  `requires` (a discard filter; a condition reading a name in play).
- `solver/rules.rs`: `classified`, plus its reads of costs (`Discard` from the hand),
  `plain_draw_ability`, `search_into_hand`, `effect_passes`.
- `solver/thin.rs`: `reads_sizes`, `draw_range`'s conditions.
- `solver/sure_outs.rs`: `sure_search`, `deck_search_filters`, `draws`.

Facts that depend on a card (does this search find it?) carry the filters and zones, not
answers. Recursion through `When` and `FlipCoin` lives in the facts once, not in each reader.
Readers that pattern-match a whole script's shape (`shuffle_then_draw`, `sure_search`,
`plain_draw_ability`) may keep their own match if the facts can't say it; list each such
exception in the facts' doc comment.

No behaviour change: the solver gives the same odds, lines and positions.

**Seams:**
- solver: every existing solver test passes unchanged, the wide-run games included (no game
  goes stale: the facts change no answer).
- solver: a test-only effect kind added only to the facts (with no other solver arm) is read
  conservatively everywhere: never inert, never harmless, not classified (extend the M6 35
  `unclassified()` guard test).

**Acceptance criteria:**

- [x] One function gives every fact the solver reads of an effect, condition and trigger kind.
- [x] No `match` on `Effect` variants is left in `solver/` outside it, but the listed
      script-shape exceptions.
- [x] Adding an `Effect` variant fails to compile only in `engine/effect.rs` (its run) and the
      facts.
- [ ] All solver tests pass unchanged; `cargo test --test solver_speed_ups stale -- --ignored`
      lists no stale game. (Tests pass. The stale list shows all six games, stale before
      this change from the card files of 603e2ae–59ebc0d: the fingerprints read card files,
      not solver code. Ticks when the owner has them rerun.)
- [x] The card-file skill's "Adding a word" checklist shrinks to the engine and the facts.
