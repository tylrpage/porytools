# Card gaps

Cards the card-writer skipped, grouped by what's missing. One entry per gap; each lists the
cards it blocks (more cards on a line = a more valuable gap to close). Remove a card when its
file lands.

## DSL word / Effect

- **Attach several Energy from the discard pile in any way you like** (1): Mega Lucario ex
  ASC-113 (Aura Jab; its Mega Brave has a card file); nearest word attaches one card to one
  Pokémon.
- **Look at the top N cards, take some** (1): Bug Catching Set PRE-102.
- **Item / Tool / Stadium filters in `dsl.rs`** (1): Secret Box TWM-163 (everything else
  exists; best next candidate for the main session).
- **Discard an Energy from the opponent's Active** (1): Goldeen PRE-20 (Whirlpool).
- **Ability condition ("has the Festival Lead Ability")** (1): Thwackey TWM-15.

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
- Flutter Mane PRE-43 (04; Hex Hurl built in M8 06), Psyduck ASC-39, Genesect SFA-40,
  Festival Grounds PRE-108, Tool Scrapper ASC-212 (04)
- Riolu ASC-112, Mega Lucario ex ASC-113 Mega Brave (05; Aura Jab stays a DSL gap)
- Kieran PRE-113 (07)

**M8** (the engine parts card text needs, built before the card run; order and design in
`docs/engine.md`, "Knock Outs, prizes and attacks (M8)"; written as each layer lands):
- **Damage order, prevention**: Battle Cage PFL-85, Shaymin DRI-10 (Flower Curtain), Rabsca
  TEF-24 (Spherical Shield), Gladion's Final Battle PBL-77 (also a "last card in hand"
  condition), Lillie's Clefairy ex ASC-76 (Fairy Zone is Weakness), Hariyama MEG-73 (Wild
  Press self-damage; Heave-Ho Catcher uses existing words), Rellor TEF-23 (self-damage).
- **Knock Out queries and prizes**: Unfair Stamp TWM-165 (its card file is written in
  `solver/src/cards/twm/`, not registered: registered, the search tells it apart from the
  blank Items and the Lucario node-26 report goes past its positions cap; owner call).
- **Damaged-by-an-attack triggers** (built, M8 08: Spiky Energy, Lucky Helmet, Punk Helmet):
  Handheld Fan TWM-150 still needs a word that moves an Energy from the Attacking Pokémon to
  1 of the opponent's Benched Pokémon.
- **Non-flat damage** (built, M8 04; new counts are new `DamageCount` arms): Dipplin PRE-10
  (20×), Rabsca TEF-24 (Psychic 10+), Lillie's Clefairy ex ASC-76 (Full Moon Rondo 20+).
- **Damage counters by effects** (built, M8 06): Flutter Mane PRE-43 (Hex Hurl), Alakazam
  MEG-56 (Powerful Hand; its card file is written in `solver/src/cards/meg/`, not registered:
  registered, Psychic Draw takes Alakazam games' nodes past the tests' position cap; owner
  call).
- **A second attack** (built, M8 07): Festival Lead on Seaking PRE-21; Goldeen PRE-20 still
  needs Whirlpool, Dipplin PRE-10 a Benched-Pokémon count for its non-flat damage.
