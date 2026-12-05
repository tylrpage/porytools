# Card gaps

Cards the card-writer skipped, grouped by what's missing. One entry per gap; each lists the
cards it blocks (more cards on a line = a more valuable gap to close). Remove a card when its
file lands.

## DSL word / Effect

- **Damage-counter placement** (2): Flutter Mane PRE-43 (Hex Hurl, in any way you like),
  Alakazam MEG-56 (Powerful Hand, counters per card in hand). Alakazam's Psychic Draw is
  covered (`when_played_from_hand_to_evolve`, as Kadabra's).
- **Attack lockout, "can't use this attack next turn"** (2): Riolu ASC-112 (Accelerating
  Stab), Mega Lucario ex ASC-113 (Mega Brave).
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
- **"Choose 1" modes** (1): Kieran PRE-113.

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
- **Tool effects** (4): Air Balloon ASC-181 (retreat cost), Brave Bangle WHT-80 (damage
  modifier), Tool Scrapper ASC-212 (discards Tools in play); Genesect SFA-40 and Lillie's
  Pearl JTG-151 above also need Tools.
- **Stadium effects, more** (1): Festival Grounds PRE-108 (blocks Special Conditions).
- **Festival Lead (double attack, Stadium check, Knock Out re-attack)** (3): Dipplin PRE-10,
  Goldeen PRE-20, Seaking PRE-21 (its Rapid Draw is fine on its own).
- **Special Energy, more** (1): Growing Grass Energy POR-86 (+20 HP to Grass Pokémon).
- **Damage prevention / static Ability** (3): Shaymin DRI-10 (Flower Curtain), Rabsca TEF-24
  (Spherical Shield), Psyduck ASC-39 (Damp, removes other Abilities).
- **Non-flat damage, more** (3): Riolu PRE-50 (Quick Attack, 10+ on heads), Dipplin PRE-10
  (Do the Wave, 20x), Rabsca TEF-24 (Psychic, 10+ per opponent Energy).
- **Damage modifiers** (3): Gladion's Final Battle PBL-77 (+80, last card in hand),
  Brave Bangle WHT-80, Kieran PRE-113 (+30 to Active ex and V).
