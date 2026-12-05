# Card gaps

Cards the card-writer skipped, grouped by what's missing. One entry per gap; each lists the
cards it blocks (more cards on a line = a more valuable gap to close). Remove a card when its
file lands.

## DSL word / Effect

- **"Played from hand to evolve" Trigger** (2): Kadabra MEG-55 (Psychic Draw), Alakazam MEG-56
  (Psychic Draw). Only `when_played_from_hand_to_bench` exists.
- **Search to the deck, with a shuffle** (1): Sacred Ash DRI-168. `Effect::Search` has no
  `to: Deck`; needs the shuffle step and an "up to" min from a public zone.
- **One-of-each search in one reveal** (3): Dawn PFL-87, Hilda WHT-84, Telepathic Psychic
  Energy POR-88 (the last is a single search, but onto the Bench from an attach trigger). A
  single `Search` has one count and one filter.
- **Stage / Evolution `Property`** (2): Dawn PFL-87 (Stage 1, Stage 2), Hilda WHT-84
  (Evolution Pokémon). Only `Property::Basic` exists.
- **Energy-card `Property`** (1): Hilda WHT-84. `Property::BasicEnergy` doesn't cover Special
  Energy.
- **Draw count read from the table or from a prior step** (2): Morty's Conviction TEF-155
  (opponent's Bench size), Gwynn PBL-78 (3 per card discarded). `Effect::Draw` takes a fixed `u32`.
- **"Up to n" discard** (1): Gwynn PBL-78. `Discard` takes an exact count.
- **Attach Energy from the discard pile** (1): Wondrous Patch PFL-94. No attach effect.
- **Devolve + "can't evolve this turn" marker** (1): Strange Timepiece MEG-128.
- **Damage-counter placement** (2): Flutter Mane PRE-43 (Hex Hurl, in any way you like),
  Alakazam MEG-56 (Powerful Hand, counters per card in hand).
- **Opponent's hand to the bottom of their deck, with "if they did" draw** (1): Special Red
  Card CRI-82. Also needs an opponent Prize-count condition (`PrizesRemaining(n)` is the
  player's, exact match).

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
