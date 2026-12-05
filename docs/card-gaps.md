# Card gaps

Cards the card-writer skipped, grouped by what's missing. One entry per gap; each lists the
cards it blocks (more cards on a line = a more valuable gap to close). Remove a card when its
file lands.

## DSL word / Effect

- **Damage-counter placement** (2): Flutter Mane PRE-43 (Hex Hurl, in any way you like),
  Alakazam MEG-56 (Powerful Hand, counters per card in hand). Alakazam's Psychic Draw is
  covered (`when_played_from_hand_to_evolve`, as Kadabra's).
- **Attack lockout, "can't use this attack next turn"** (2): Riolu ASC-112 (Accelerating
  Stab), Mega Lucario ex ASC-113 (Mega Brave). M6b 05.
- **Attach several Energy from the discard pile in any way you like** (1): Mega Lucario ex
  ASC-113 (Aura Jab); nearest word attaches one card to one Pokémon.
- **Look at the top N cards, take some** (1): Bug Catching Set PRE-102.
- **Item / Tool / Stadium filters in `dsl.rs`** (1): Secret Box TWM-163 (everything else
  exists; best next candidate for the main session).
- **Self-damage step** (1): Rellor TEF-23 (Slight Intrusion).
- **Discard an Energy from the opponent's Active** (1): Goldeen PRE-20 (Whirlpool).
- **Ability condition ("has the Festival Lead Ability")** (1): Thwackey TWM-15.
- **Nullify an attack unless a Pokémon is on the Bench, and ignore Weakness/Resistance** (1):
  Solrock ASC-106 (Cosmic Beam).
- **"Choose 1" modes** (1): Kieran PRE-113. M6b 07.

Closed 2026-12-04 (words in `docs/engine.md`, "Words from card-gaps.md"): the evolve trigger,
a discard-pile search into the deck, one-of-each searches (no word: one search per kind),
the Stage, Evolution and Energy filters, draws for each Benched Pokémon or discarded card,
"up to n" discards, attaching from the discard pile, devolving, and Special Red Card's words.

## Rules layer (needs a ruling or engine layer, not just a word)

Split by the M6b grill (2026-12-05): a card goes to M6b when any part touches costs, the
Active Spot, Abilities or lockouts; pure damage, prevention and prize cards wait for M8.

**M6b** (ticket in brackets; written once its layer lands, by the card-writer where possible):
- Mist Energy TEF-161 (01; prevention declared), Growing Grass Energy POR-86 (01; +20 HP declared)
- Nighttime Mine ASC-197, Air Balloon ASC-181 (02)
- Brave Bangle WHT-80 (03: supported, its damage declared)
- Flutter Mane PRE-43 (04; Hex Hurl stays a DSL gap), Psyduck ASC-39, Genesect SFA-40,
  Festival Grounds PRE-108, Tool Scrapper ASC-212 (04)
- Riolu ASC-112, Mega Lucario ex ASC-113 Mega Brave (05; Aura Jab stays a DSL gap)
- Enriching Energy SSP-191, Telepathic Psychic Energy POR-88 (06)
- Kieran PRE-113 (07)

**M8:**
- **Damage, prevention, prizes**: Lillie's Pearl JTG-151 (prizes), Battle Cage PFL-85,
  Shaymin DRI-10 (Flower Curtain), Rabsca TEF-24 (Spherical Shield; Psychic is 10+),
  Gladion's Final Battle PBL-77, Lillie's Clefairy ex ASC-76 (Fairy Zone is Weakness; Full
  Moon Rondo 20+).
- **Non-flat damage**: Riolu PRE-50 (10+ on heads), Dipplin PRE-10 (20x).
- **Festival Lead (double attack, Knock Out re-attack)**: Dipplin PRE-10, Goldeen PRE-20,
  Seaking PRE-21 (its Rapid Draw is fine on its own).
