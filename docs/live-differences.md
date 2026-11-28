# PTCG Live vs the official rules

Where PTCG Live behaves (or words its log) differently from the official rules and card
text. The engine follows the official rules (`docs/engine.md`); the Live log importer reads
Live's behaviour. Add a row whenever one turns up, with the card or rule and the source (a
log fixture, a ruling).

| Card / rule | PTCG Live | Official | Source |
|---|---|---|---|
| Simultaneous triggers | Fixed order: by board area, then a priority on each effect; triggers from moving, attaching or evolving go first. No player choice | The controlling player chooses the order | PTCG Live 1.44.0 |
| Checkup order | Fixed: Special Conditions, then Stadium effects, then Abilities. No player choice | The player whose turn is next orders the Checkup effects around the Special Conditions block | PTCG Live 1.44.0; rulebook 2026 p. 15 |
| Dragapult ex, Phantom Dive (log text) | The log names the wrong player's Pokémon as the target of the damage counters | Counters go on the opponent's Benched Pokémon | Owner's game, `docs/game-format.md` example 3 |
