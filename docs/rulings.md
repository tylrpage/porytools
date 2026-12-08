# Rulings

Where a card's effect or a rule is unclear, look here before asking the owner. An
unattended session (the work queue, `tools/queue/`) settles a ruling from these sources by
itself when one of them answers it, and parks the issue for the owner only when none does.

## Where to look, in order

1. **Owner rulings** (below): binding for porytools. They fill gaps the official sources
   leave.
2. **The rulebook**: the latest official one,
   [the DLR rulebook](https://www.pokemon.com/static-assets/content-assets/cms2/pdf/trading-card-game/rulebook/dlr_rulebook_en.pdf).
   When a newer rulebook comes out, the owner replaces this link.
3. **The Pokémon Rulings Compendium** ([compendium.pokegym.net](https://compendium.pokegym.net/ruling/)):
   official rulings (TPCi Rules Team, set FAQs), each with its source and date. Pages are
   large; go straight to what you need:
   - one card's rulings: `https://compendium.pokegym.net/category/<section>/<card-slug>/`,
     sections `1-errata`, `2-meta-rulings`, `3-attacks`, `4-abilities`, `5-trainers`,
     `6-energy`, `7-gameplay` (e.g. `.../category/5-trainers/ultra-ball/`);
   - a keyword search: `https://compendium.pokegym.net/?s=Ultra+Ball` (plain text: it also
     finds other cards that mention the name);
   - general rules: the "… in General" entries of each section.

**Precedence.** Official rules and rulings (2, 3) win over PTCG Live; a difference goes in
`docs/live-differences.md`. If an official source contradicts an owner ruling, don't change
either: ask the owner. A newer official ruling beats an older one.

**When a source settles it:** cite it in the card file's comment (the rulebook's section, or
the compendium ruling's URL and date) and build; no question for the owner.

**When none does:** ask the owner, quoting what each source says (or that it says nothing),
with your default. The owner's answer becomes a row below, dated, plus a test and a comment
in the card file.

Don't ask what the card text plus the general rules already settle (e.g. the
[Playing a card](#playing-a-card) rulings below): there are many cards to write.

## Owner rulings

Where each is built is in brackets; the spec there has the detail.

### Playing a card
- A card can't be played when its text sets a condition for playing it that isn't met
  (Ultra Ball needs 2 other cards to discard; Rare Candy with no Basic and Stage 2 that fit),
  or when what **both players can see** shows every step would do nothing (a search of an
  empty deck or onto a full Bench, a switch with an empty Bench). The shuffle after a
  search isn't an effect of its own. [`docs/engine.md`, "Playing a card whose effect would
  do nothing"; `ConditionNotMet`, `WouldHaveNoEffect`]
- Hidden information never stops a card: Poké Pad plays with no Pokémon left in the deck.
  The check reads only public things (counts, the table), never the deck or prizes.
- An empty deck is public: a card or Ability that searches, looks at or draws from the deck
  can't be used with 0 cards there (Ultra Ball, Poké Pad, Dudunsparce, Meowth ex). Lillie's
  Determination does nothing only with no other card in hand and an empty deck.
  (2026-11-28, confirmed 2026-11-29)
- Failing to find follows the same public-knowledge rule: an effect is carried out as far as
  it can be with what both players know. A search for a kind of card ("a Pokémon", "a Basic
  Energy") may find nothing even when the deck holds one, since whether it does is hidden. A
  search for "any card" must take one when the deck has cards, since that is public.
  (2026-12-07)
- "Up to N" in a Trainer or an Ability, over cards both players can see (in play, the
  discard pile), must take at least 1 when there is one: Tool Scrapper discards at least 1
  Tool, Sacred Ash and Night Stretcher take at least 1 card. With none there, the card does
  nothing and can't be played (above). Over hidden cards (a deck search) it may take 0, as
  above. An attack's "up to" may take 0: Mega Lucario ex's Aura Jab may attach no Fighting
  Energy. (2026-12-07) The compendium says the same and covers every zone: "For effects of
  attacks, if a card uses the phrase "up to X" you can choose any number between 0 and the
  maximum. For other effects (such as the effects of Trainer cards and Abilities), you can
  choose any number between 1 and the maximum." "Any amount" / "any number" may take 0
  ([TPCi Rules Team, 2026-02-19](https://compendium.pokegym.net/ruling/2301/)). So a choice
  from the hand takes at least 1 too (Gwynn discards at least 1 Pokémon). [`up_to`,
  `Count::least` in `solver/src/engine/effect.rs`]
- The same rules apply to Abilities (activated and triggered). An attack has no costs or
  "would do nothing" check: an attack is legal whatever its effect does.
- Switching by an effect isn't the turn's retreat. An effect putting a Pokémon onto the
  Bench (Precious Trolley) never fires "when you play this Pokémon from your hand onto your
  Bench".

### Attacks
- Coin flips in an attack: a flip that changes the attack's damage ("If heads, this attack
  does 30 more damage", "If tails, this attack does nothing") comes before the damage; a
  flip for a side effect ("If heads, … is now Paralyzed") comes after it, as Zeraora's
  does. Confusion's flip comes before the attack. (2026-11-29)

### Setup
- Player 0 (the decklist's player) calls the opening coin flip; the rulebook doesn't say
  who calls. (2026-11-28) [`docs/engine.md`, Setup]
- Cards drawn for the opponent's extra mulligans stay in hand: Basics drawn this way can't
  be Benched during the setup, only on the player's turn. (2026-11-28)

### Between turns
- When both players must promote a new Active, the player whose turn would be next
  promotes first. [`docs/engine.md`, check ladder]
