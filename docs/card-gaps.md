# Card gaps

Cards the card-writer skipped, grouped by what's missing. One entry per gap; each lists the
cards it blocks (more cards on a line = a more valuable gap to close). Remove a card when its
file lands.

## DSL word / Effect

- **Damage-counter placement** (2): Flutter Mane PRE-43 (Hex Hurl, in any way you like),
  Alakazam MEG-56 (Powerful Hand, counters per card in hand). Alakazam's Psychic Draw is
  covered (`when_played_from_hand_to_evolve`, as Kadabra's).

Closed 2026-12-04 (words in `docs/engine.md`, "Words from card-gaps.md"): the evolve trigger,
a discard-pile search into the deck, one-of-each searches (no word: one search per kind),
the Stage, Evolution and Energy filters, draws for each Benched Pokémon or discarded card,
"up to n" discards, attaching from the discard pile, devolving, and Special Red Card's words.

## Rules layer (needs a ruling or engine layer, not just a word)

- **Special Energy** (3): Mist Energy TEF-161 (prevents attack effects), Enriching Energy
  SSP-191 (attach trigger, draw 4), Telepathic Psychic Energy POR-88 (attach trigger, Bench
  search).
- **Stadium effects** (2): Nighttime Mine ASC-197 (attack cost modifier), Battle Cage PFL-85
  (damage-counter prevention on the Bench).
- **Static Ability / restriction layer** (3): Flutter Mane PRE-43 (opponent's Active has no
  Abilities), Genesect SFA-40 (no ACE SPEC while a Tool is attached), Lillie's Clefairy ex
  ASC-76 (Fairy Zone Weakness modifier).
- **Non-flat damage** (1): Lillie's Clefairy ex ASC-76 (Full Moon Rondo, 20+ per Benched).
- **Prize-modifying Knock Out effect (M8) + Tool** (1): Lillie's Pearl JTG-151.
