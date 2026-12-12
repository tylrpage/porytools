# Game record format (v1)

One format for solver output, replays, imported games, and mid-game analysis. Decided with
the owner in the M3 design session (2026-11-24); this file is the spec. The Rust types in
`solver/src/game/` (serde) are the source of truth, and the TS types in
`web/src/game/types/` are generated from them (ts-rs).

## Decisions

| Topic | Decision |
|---|---|
| Truth | A record **spells out every change** (what moved where, what was revealed). Applying it needs card *data* (names, kinds, stages) but never card *effects*, so unmodeled cards, manual recordings and Live imports all load. Legality is checked separately by the engine (`docs/engine.md`, M4+), never by the fold. |
| Viewpoint | Each record has a `viewpoint`: player `0`, player `1`, or `"all"`. Events hold only what that viewer learned. An `"all"` record (solver, sims) can be **projected** to one player's view. |
| Branching | A record is a **tree** of nodes. The state at a node is the fold of the path from the start to it. Linear records need no extra syntax. |
| Card identity | Cards are **instances** only while they can be tracked. The unordered part of a deck is a pool of counts, and a shuffle ends instances (no one can know it's "the same Pidgey" afterwards). |
| Copies | A record holds **no guesses** ([ADR 0001](adr/0001-no-guesses-in-records.md)): when a source doesn't say which copy (or which print), the source's tool settles it (an import asks the player). Copies that can't be told apart (same card, same state) need no settling. Hidden information (unknown prizes, the opponent's hand) is unknown, not a guess. Events the source never states, but the rules or a known card effect imply, are flagged `inferred`. (`guessed` + `alternatives` existed in M3; removed in M3.5.) |
| Players | Always two. A goldfish opponent is an empty placeholder. No usernames: the UI says "You" / "Opponent" from the viewpoint (or "Player 1/2" for `"all"`). |
| Derived facts | **State is the table plus the history; everything else is a query.** The state stores only what's physically on the table (zones, stacks, damage counters, Special Conditions). "Supporter played this turn", "came into play this turn", "KO during your opponent's last turn", "under Itchy Pollen" are Rust query functions over the state and its history, like Pichu's `CardQueries`. New card conditions are new code, not new stored fields. |
| Turns | Stored as **one global number**: turn 1 is the first player's first turn, turn 2 the second player's first, and so on (0 = setup). The UI always shows the player's own count, "Your turn 2", as players say it and as the odds page uses it. |
| Attacks, Abilities | Attacks by **position** on the card (`"attack": 1`), shown by name. A Pokémon has at most one Ability, so using it needs no index. |
| Start | A record **always starts from a new game**: just the two decks. Setup (coin flip, hands, mulligans, prizes) is logged as events, so every state has its full history and every query can be answered. Analysis always runs on a state inside a full record; tools that build a record reaching a wanted position come later. There are no mid-game snapshots with extra facts attached. |
| Cards | Referenced by print ID **as listed** (`TEF-23`), resolved with `CardDb.cardOfPrint`, like share links. Cards with no known print (an opponent's) use the display print. |
| Fold | Rust, compiled to WASM for the site, so the solver and the viewer share one implementation. |
| Encoding | Canonical form is JSON (below). A compact URL encoding comes with share links (M12). |

## Record

```jsonc
{
  "format": "porytools-game",
  "version": 1,
  "viewpoint": 0,                 // 0 | 1 | "all"
  "source": "ptcgl-import",       // "solver" | "manual" | "ptcgl-import" | "handwritten"
  "players": [
    { "decklist": [["TEF-23", 1], ["PRE-9", 4]] },   // optional; usually only the viewer's
    {}
  ],
  "start": { /* the two decks; see State below */ },
  "nodes": [ /* Node, in order */ ]
}
```

Readers reject an unknown `format` or a `version` above what they know. Bump `version` on any
change old readers would misread, and add a migration from the previous version.

### Nodes (the tree)

```jsonc
{ "action": { /* Action */ } }                         // child of the previous node
{ "parent": 12, "label": "Alternative: Nest Ball first", "action": { … } }
{ "parent": null, "action": { … } }                    // child of the start state
{ "called": true, "action": { "type": "openingHand", … } }   // the hand was named
```

- `parent` defaults to the previous node (the first node's default is the start), so a linear
  record is just a list of actions. `parent` must point to an earlier node.
- `"called": true` marks a node whose chance outcome (a draw, a flip, prizes) the driver
  named instead of leaving it to luck (`docs/engine.md`, "Commands, choices, chance"). The
  outcome itself is stored as ordinary changes; its probability is a query, never stored.
  Missing means `false`.
- The **main line** follows each node's first child. Other children are branches, optionally
  with a `label`. Solver results (probabilities at a node) can go in an `annotations` object
  later; readers ignore keys they don't know.
- A branch can be a choice (a different decision) or chance (a different draw); which one
  follows from the action.

## Actions and changes

An **action** is one main entry: something a player did, or a rule step. It carries a list of
**changes**, which are the only thing that alters the state. This matches PTCG Live's
battle log (main entry + sub-entries) and its engine (`PlayerOperation` → `ActionModification`s).

```jsonc
{ "type": "playCard", "player": 0, "card": 1, "changes": [ … ] }
```

Every action and change may also have:
- `"flag": "inferred"`: not in the source, implied by the rules or by a known card effect.

### Action types

| Action | Fields | Notes |
|---|---|---|
| `openingCoinFlip` | `caller`, `call` (`heads`/`tails`), `winner` | The engine also writes the `coinFlip` change; a Live import has none. |
| `chooseFirst` | `player` (who chose), `first` | Sets who goes first. |
| `openingHand` | `player` | Draw 7. |
| `mulligan` | `player` | Reveal, shuffle back, draw 7. |
| `placeStart` | `player` | Face-down Active and Bench. |
| `setPrizes` | `player` | 6 face-down prizes. |
| `mulliganDraws` | `player`, `count` | "May draw a card for each *extra* mulligan their opponent took"; the cards stay in hand (owner ruling: drawn Basics aren't Benched during the setup). |
| `revealStart` | | Flip the starting Pokémon face up. |
| `startTurn` | `player` | Includes the draw for turn (or the deck-out loss). |
| `playCard` | `player`, `card` | Item, Supporter, Stadium, or Tool. |
| `playBasic` | `player`, `card` | To the Bench from hand. |
| `evolve` | `player`, `card`, `onto` | |
| `attachEnergy` | `player`, `card`, `onto` | The once-per-turn attachment from hand. Attachments by effects are changes inside other actions. An attach trigger's changes (Enriching Energy's draw, Telepathic Psychic Energy's Bench search and shuffle) go inside it, after the `move`; an attachment by an effect fires none. A Live import writes the trigger as the log does, a `trigger` action of the Energy right after. |
| `retreat` | `player`, `pokemon`, `to` | |
| `useAbility` | `player`, `pokemon` | The Ability of the Pokémon's top card (at most one per card). |
| `useStadium` | `player`, `card` | Using the Stadium in play ("once during each player's turn, that player may…"), its changes inside. Not an Ability: what stops Abilities doesn't stop it. Live logs it as "played Prism Tower." with Prism Tower in the Stadium spot (a Stadium can't be played with one of the same name in play). |
| `trigger` | `player`, `card` | Effects that fire by themselves (on play, on KO…). |
| `attack` | `player`, `pokemon`, `attack` (position), `from`? | Position in the top card's attacks; `from` is the Tool that grants it (Technical Machine: Fluorite, Core Memory, Mega Rayquaza Cap), indexing that card's attacks. |
| `checkup` | | Pokémon Checkup between turns, after `endTurn`. The engine writes it only when Checkup does something (M4 14). |
| `knockOut` | `pokemon` | How it happened is a query: a KO right after an `attack` is "by an attack", inside `checkup` it's from Checkup. |
| `takePrizes` | `player`, `count` | |
| `promote` | `player`, `pokemon` | New Active after a KO. |
| `endTurn` | `player` | Usually `inferred` after an attack. |
| `endGame` | `winner` (`0`/`1`/`null` for a tie), `reason` | `reason`: `prizes`, `noPokemon`, `deckOut`, `concede`, `other`. |

### Change types

`Loc` is a location (below). `NewCard` is `{ "id": 14, "card": "MEE-1" }`, or `{ "id": 14 }`
when its identity is unknown to the viewer.

| Change | Fields | Effect |
|---|---|---|
| `draw` | `player`, `cards: NewCard[]` | From the top of the deck to hand: known top cards first, then the pool, then known bottom cards. |
| `fromDeck` | `player`, `cards: NewCard[]`, `to: Loc`, `seen`? | Search or look: takes cards from the pool. |
| `move` | `cards: id[]`, `to: Loc` | Moves exactly those instances. |
| `toDeck` | `cards: id[]`, `pos` (`pool`/`top`/`bottom`/`bottomGroup`) | Into the pool ends the instances. `bottomGroup`: on the bottom as one group with no order inside (a hand shuffled first, Special Red Card's). |
| `shuffle` | `player` | Known top and bottom cards rejoin the pool; their instances end. |
| `reveal` | `cards: { id: print }`, `to` (`0`/`1`/`all`) | Makes identities known. |
| `lookAtDeck` | `player`, `contents`?: `[print, count][]` | The player sees their whole deck (e.g. a search). Its known top and bottom cards rejoin the pool first, prints counted, as at the search's shuffle (M6a 21), so the search finds them like any other card; `contents` is the whole deck then. In the other player's projection it is a `shuffle` (they see the search, not the deck). Without `contents`: they saw it, but the record doesn't know all of it (a Live import with unknown prizes); the consistency check skips it. |
| `switch` | `player`, `bench: id` | Swaps the Active with that Benched Pokémon. |
| `damage` | `pokemon`, `amount` | Damage, after Weakness and Resistance. Stored as counters. |
| `counters` | `pokemon`, `count` | Damage counters placed directly. |
| `heal` | `pokemon`, `amount` | |
| `condition` | `pokemon`, `add`? / `remove`? | `asleep`, `confused`, `paralyzed`, `poisoned`, `burned`. |
| `coinFlip` | `result` | |
| `choose` | `what`, `value` | A choice that changes nothing on the table but that later queries need, e.g. "choose a type" for a damage-prevention effect. `what: "duringThisTurn"` marks a played card's "During this turn, …" effect in force as its step ran, `value` its place among the card file's such effects (M8 12, `docs/engine.md` "Choose 1" modes). |

`seen` on `fromDeck` (only in `"all"` records): who saw the cards, `owner` (default) or
`all` (the card says "reveal it"). Projection uses it. In a player-view record it is
omitted: if a change names a card, the viewer saw it.

### Locations

```jsonc
{ "zone": "hand", "player": 0 }
{ "zone": "deck" }          // the pool; also "deckTop", "deckBottom"
{ "zone": "active" }  { "zone": "bench" }  { "zone": "discard" }  { "zone": "prizes" }
{ "zone": "lostZone" }  { "zone": "stadium" }   // a Legendary Stadium is 2 cards, played together
{ "zone": "pending" }       // being played or looked at, like Live's *Pending positions
{ "zone": "stack", "on": 15 }      // evolve: goes on top of that Pokémon
{ "zone": "attached", "on": 15 }   // Energy, Tools
```

`player` defaults to the card's owner. A Pokémon in play is referenced by **any card in its
stack** (canonically the bottom card, which survives evolution).

## State

The fold's output. A record's `start` is a new game, so it holds only the two decks (Rust
`Start`); everything else starts empty, zero, or `null`:

```jsonc
"start": {
  "players": [
    { "deck": { "count": 60, "contents": [["TEF-23", 1], ["PRE-9", 4] /* … */] } },
    { "deck": { "count": 60 } }
  ]
}
```

```text
State
  phase          setup | play | ended
  firstPlayer    0 | 1 | null
  turn           n                             global: 0 setup, 1 = first player's T1, 2 = second player's T1…
  cards          id → { owner, card: print | null }   every live instance
  players[2]     PlayerState
  stadium        id[]                          0, 1, or 2 (Legendary Stadium) cards; owner = the cards' owner
  result         { winner, reason } | null
  history        the actions so far (the path from the start), indexed by turn

PlayerState
  deck           { top: id[], count, contents: [print, count][] | null, bottom: id[],
                   bottomGroups: number[] }
  hand           id[]
  active         Pokemon | null
  bench          Pokemon[]                     order is display only
  discard        id[]                          oldest first
  prizes         id[]
  lostZone       id[]
  pending        id[]
  mulligans      n

Pokemon
  stack          id[]                          bottom → top; top is the Pokémon
  attached       id[]
  counters       n                             damage counters (damage = 10 × counters)
  conditions     { rotation: asleep|confused|paralyzed|null, poisoned, burned }
  faceDown       bool                          during setup
```

**The passive opponent** (a game from a decklist alone, `docs/engine.md`) starts with a deck
of **60**, like any deck (owner ruling): 59 unknown cards plus the **placeholder Pokémon**, whose print is the
reserved `"placeholder"` (shown as "Opponent's Pokémon"; it isn't in the card data). Their
`placeStart` takes it out with a `fromDeck` to the Active Spot, so it becomes an instance
like any other and no other change type is needed; then 7 in hand, 6 prizes and 46 in the
deck remain.

`deck.contents` is the pool's exact contents when the viewer knows them (their own deck in a
new game, or after `lookAtDeck`), else `null`. What a player's unknown cards *could* be (deck
pool, prizes, the opponent's hand) is derived: decklist minus every known instance.

### Automatic bookkeeping

The fold applies these rulebook facts itself, because no card changes them:
- A Basic moved into the Active Spot or Bench from outside play becomes a new Pokémon.
- A card moved onto a `stack` (evolving), or a Pokémon moving to the Bench, clears its
  Special Conditions ("When a Pokémon evolves or moves to the Bench, it recovers from all
  Special Conditions").
- Moving a card of a Pokémon's stack to the Active Spot or the Bench moves the whole
  Pokémon (promote, Switch effects); `switch` swaps the Active with a Benched Pokémon.
- When a Pokémon has no cards left (stack and attachments), it is removed with its counters.
  A KO can move the stack and the attachments in separate changes.
- Pokémon put into play during setup, before `revealStart`, are face down; `revealStart`
  flips them after its `reveal` changes.
- `startTurn` advances `turn`; `mulligan` counts toward `mulligans`; `chooseFirst` sets
  `firstPlayer`; `endGame` sets `result`.
- `toDeck` with `top` lists cards top first (the first listed ends on top); `bottom` lists
  them top to bottom. Drawing takes known top cards first, then new instances
  from the pool, and only once the pool is empty the known bottom cards, from the top down
  (M5 05): a drawn `NewCard` must name the instance it takes.
- `deck.bottomGroups` splits `bottom` into groups top to bottom, by size (they sum to its
  length). A card put on the bottom on its own is a group of 1; `toDeck` with `bottomGroup`
  makes its cards one group, whose order no one knows, so the record never fixes it
  (issue #45). A draw that reaches a group takes any of its cards: the `NewCard` names one
  of them. In the engine, a draw that takes part of a group whose cards differ is a chance
  by print over the group (after the pool's chance, if the draw takes the pool too); a
  part of a group whose cards the viewer doesn't all know is unsupported. A `shuffle` or a `lookAtDeck`
  (a search of the whole deck) returns the known top and bottom cards to the pool, their
  prints counted in its contents (M6a 21; owner, 2026-12-07: every whole-deck search ends
  with a shuffle, and which copy it found doesn't matter). A look at the top N isn't a
  whole-deck search and leaves them.
- Healing more than a Pokémon's damage heals it to 0. Damage must be a multiple of 10.

Effects of attacks also end when a Pokémon evolves or goes to the Bench. Those effects
aren't stored, so this is handled in the queries (below), not by the fold.

The fold checks only **consistency**, after each action: every instance is in exactly one
place, IDs are unused when created, counts never go negative, known deck contents match
the pool and hold every card taken from it, a revealed card keeps its identity, and cards
in public zones (in play, discard, Lost Zone, Stadium) have known identities (face-down
setup Pokémon excepted). It does not check legality. A card leaving a known pool unseen
(e.g. face-down prizes) makes the pool's contents unknown again.

### Queries

Everything the rules or a card asks about that isn't on the table is a **query**: a Rust
function over the state and its history (`queries.rs`, after Pichu's `CardQueries`).
Examples:
- `supporter_played_this_turn(state, cards, player)`: this turn's history has a `playCard` of a Supporter by that player (M4 07).
- `stadium_played_this_turn(state, cards, player)`: the same, of a Stadium (M4 16).
- `stadium_used_this_turn(state, player, card)`: this turn's history has a `useStadium` of that Stadium card by that player (M6c 15).
- `tool_limit(state, pokemon)`: how many Tools fit on a Pokémon, 1 by the rules (M4 16).
- `entered_play_turn(state, pokemon)`: the turn of the change that put its bottom card into
  play. Evolution legality uses it (M4 04, with `last_evolved_turn`).
- `items_locked(state, player)`: during that player's turn, the opponent's previous turn
  used Budew's Itchy Pollen. Nothing is stored; knowing Budew's attack is enough.
- `knocked_out_last_turn(state, player)`: a `knockOut` of that player's Pokémon during the
  opponent's last turn, not in the Checkup after it (Unfair Stamp, Fezandipiti ex; M8 03).
- `knocked_out_by_attack_damage(state, pokemon, at)`: the Knock Out at `at` came right after an
  `attack` whose `damage` change hit that Pokémon; who attacked and with what (M8 03).
- `paralysis_ends(state, pokemon)`: the global turn after whose Checkup a Paralyzed Pokémon
  recovers: its owner's next turn after the one Paralyzed was added in (M4 14).

Queries are the only way rules code and card effects read derived facts. A query may cache
(the solver will want per-turn summaries), but callers never know.

## Projection (`"all"` → one player)

`project(record, player)` returns that player's view: identities they didn't see become
unknown (opponent's draws, prizes, `fromDeck` without `seen: all`), `lookAtDeck` by the
opponent is dropped, and `deck.contents` follows the same rule. Each change type has a
default for who sees it: `draw` → owner, `fromDeck` → `seen` (into prizes: no one, they're
face down; into a public zone: everyone), `reveal` → `to`. When a card the player hadn't
seen enters a public zone or their own hand or pending zone (a prize taken, the opponent's
played card), projection adds a `reveal` (to `all` or to the player), so the projected
record still folds. The opponent's decklist is dropped.

**Both players** (M5): the replay viewer's union of the two projections: every identity
either player saw, nothing neither saw (prizes before their owner's first deck search, an
unsearched deck's contents).

## State and query registry

**Every fact the state stores, and every query, with what needs it.** When a new card
needs something that isn't here, that's a code change: usually a new query (add a row,
then the Rust function and its test); rarely new table state (only for something physical
on the table). The card-effect authoring skill (M4) points here.

### Stored (the table)

| Fact | Where | Needed by |
|---|---|---|
| Deck pool count, known top/bottom, known contents | `PlayerState.deck` (the known top and bottom rejoin the pool at a shuffle or a whole-deck search) | Draws, searches, Recon Directive (bottom), deck-out |
| Bottom groups with no order (`deck.bottomGroups`) | `toDeck` with `bottomGroup` makes one; draws take from the upper group; a shuffle or a whole-deck search clears them with the bottom | Special Red Card's hand on the bottom (issue #45): a draw that reaches it is a pick from the group (a chance in the engine), not the first card listed |
| Hand, discard, Lost Zone, prizes | `PlayerState` | Every zone rule; Lost Zone (out of play, rulebook appendix 8) |
| Pending zone | `PlayerState.pending` | Cards being played (an Item while its effect runs, M4 05) or looked at (Recon Directive's 2) |
| Mulligan count | `PlayerState.mulligans` | Opponent's extra draws |
| Evolution stack, attachments | `Pokemon` | Evolution, KO discards, Energy costs, Tools (incl. attacks granted by Tools) |
| Damage counters | `Pokemon.counters` | KOs, damage goals (M8) |
| Special Conditions | `Pokemon.conditions` | Checkup (M4 14: Poisoned and Burned counters, Burned and Asleep flips, Paralyzed ends); Asleep/Confused/Paralyzed replace each other, Poisoned/Burned stack; Asleep and Paralyzed stop attacking and retreating, Confused flips before attacking (M4 13) |
| Face-down during setup | `Pokemon.faceDown` | Setup |
| Who goes first, global turn | `State` | Whose turn; going first: no Supporter, no attack on turn 1 |
| Stadium cards in play | `State.stadium` | Replacing it discards to the owner's discard; Legendary Stadiums are 2 cards |
| Result | `State.result` | Win by prizes / no Pokémon / deck-out; ties (Sudden Death) |
| History | `State.history` | Every query below |

### Queries (from table + history)

| Query | Reads | Needed by |
|---|---|---|
| Supporter played (`supporter_played_this_turn`) / Stadium played (`stadium_played_this_turn`, M4 16), Energy attached (`energy_attached_this_turn`), retreated this turn (`retreated_this_turn`), Stadium used (`stadium_used_this_turn`, M6c 15) | This turn's actions | Once-per-turn rules; `supporter_played_this_turn` (M4 07) is a `playCard` of a Supporter card (card data); `energy_attached_this_turn` (M4 03) counts only the `attachEnergy` action, not Energy attached by effects; `retreated_this_turn` (M4 04) only the `retreat` action, not a switch by an effect |
| Attack cost met (engine `cost_met`, `turn.rs`) | Energy provided by each card attached to the Active | Attacking, the Can attack goal: a matching of units to symbols (`cards::pays_cost`) |
| Turn a Pokémon came into play / last evolved (`entered_play_turn`, `last_evolved_turn`) | Changes that moved its bottom card into play from outside it (moving within play doesn't count), then cards onto its stack | No evolving on its first turn in play or twice in a turn (M4 04), by `Evolve` or Rare Candy (M4 09); no evolving on either player's first turn is the global turn alone |
| Devolved this turn (`devolved_this_turn`) | Changes this turn that moved some cards of its stack out of play while the rest stayed (stacks followed through the whole history) | "That Pokémon can't evolve this turn" (Strange Timepiece): `DevolvedThisTurn` for `Evolve` and Rare Candy |
| Ability used this turn, per Pokémon (`abilities_used_this_turn`) | This turn's `useAbility`, since the Pokémon last evolved or entered play (a card back to the hand and played again is a new Pokémon, owner 2026-11-29) | "Once during your turn" (`once_per_turn` in a card file, `AbilityAlreadyUsed`, M4 10: Dudunsparce) |
| Abilities used this turn, per player (`ability_uses_this_turn`: the card that used each) | This turn's `useAbility`, the user's top card then, through every card put onto its stack (`evolve`, Rare Candy's `move` inside a `playCard`) and every card leaving play; by the Ability's name, whatever happened to the Pokémon after (owner, 2026-11-29) | "You can't use more than 1 Lunar Cycle Ability each turn" (Lunatone, Fezandipiti ex, Pecharunt ex…); Meowth ex: any "Last-Ditch" Ability (`only_one_per_turn_named` in a card file, `NamedAbilityUsed`, M4 11) |
| Triggers waiting to resolve (engine, `trigger.rs`) | The latest action that isn't a `useAbility` or a `trigger` (what it fired: a `playBasic`'s moves to the Bench; an `attack`'s `damage` to a Pokémon of the opponent's that was their Active just before it, read from the record folded to there, for the cards attached to it), less the `useAbility` or `trigger` of each since; declined "may"s are in the engine session only | Triggered Abilities (M4 11: Meowth ex's Last-Ditch Catch); "is damaged by an attack" (M8 08: Spiky Energy, Lucky Helmet, Punk Helmet) |
| Attacks used | `attack` actions | "If this Pokémon used X during your last turn" |
| Cards played this turn | `playCard`, `playBasic`, `evolve` | "If you played X this turn" |
| KOs during a turn (`knocked_out_last_turn(state, player)`, M8 03) | A `knockOut` of the player's Pokémon in the opponent's last turn (the global turn before the player's), before that turn's `endTurn`: Checkup is between turns (TPCi, [ruling 1184](https://compendium.pokegym.net/ruling/1184/)). Any way: by attack damage, by counters, by an Ability | Unfair Stamp (TWM-165); Fezandipiti ex Flip the Script |
| Knocked Out by damage from an attack (`knocked_out_by_attack_damage(state, pokemon, at)`, M8 03) | The action before the `knockOut` at `at` (or before the one the check ladder is about to write, `at` the history's length), past the other Knock Outs of the same check ladder and the `trigger`s the attack fired (Spiky Energy): an `attack` with a `damage` change to that Pokémon. Not `counters` from an attack's text, not Checkup, not an Ability. Gives the attacking player, the attacking Pokémon (its top card then by `stack_before`) and the attack's place | Prize-card modifiers' conditions (Lillie's Pearl, Briar); "If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn" (Koraidon ex) later |
| Items locked | Opponent's last turn: Budew Itchy Pollen | Budew (ASC-16) |
| Paralysis ends (`paralysis_ends`) | The turn of the latest `condition` change that added Paralyzed to any card of the Pokémon, and who goes first | Checkup: recovers at the Checkup after its owner's next turn (M4 14) |
| Bench limit (`bench_limit`) | 5 by the rules (effects that change it come with their cards) | Placing the start, playing Basics to the Bench (M4 03), Buddy-Buddy Poffin (M4 06); later Area Zero Underdepths |
| Tool limit (`tool_limit`) | 1 by the rules (effects that change it come with their cards) | Playing a Tool (M4 16) |
| Pokémon in play by name (`Condition::InPlayNamed`, engine `effect.rs`) | The top card's name of the player's Active and each Benched Pokémon (or the Benched only, `.on_bench()`) | "If you have Solrock in play" (Lunatone's Lunar Cycle, M6 21); "if you don't have Lunatone on your Bench" (Solrock's Cosmic Beam, M8 05) |
| More damage this turn (engine `more_damage_this_turn`, `turn.rs`) | This turn's `playCard` actions of the player, and each card's card file: the N of every `more_damage_this_turn(N)` step it always runs | Attack damage, step 2 (M6 35: the test-only Damage Item; Premium Power Pro later) |
| Energy provided (`cards::energy_provided(card, holder)`, M6b 01) | The Energy card's data (a Basic Energy: one unit of its type) or card file (`provides`, the last entry whose condition on the holder's top card holds; no file: nothing), the top card of the Pokémon it's attached to | Attack costs, Retreat Costs (minimal sets of cards), the Energy attached goal part (units by type, cards for Any; `docs/engine.md` "Continuous effects"); M8 "for each Energy attached". `cards::energy_may_provide(card)` is the most it may provide anywhere, for the solver's ceiling and which cards a goal names |
| Attack cost / Retreat Cost (`engine::continuous::attack_cost(s, player, attack)`, `retreat_cost(s, player)`, M6b 02) | The Active's top card's printed cost, then the modifiers of that kind that apply (`docs/engine.md`, "Continuous effects"): from the Stadium in play, each Pokémon in play's Ability and attached Tools and Energy (both players'), and the attack's own; a set wins, else additions then reductions, no symbol below 0 | Attacking, retreating (which Energy can pay), the Can attack goal; the solver's ceiling reads the least the cost may be |
| Continuous effects (`CardDef::continuous`, M6b 02) | The card files: each `Modifier`'s source, target (role and filter), conditions (on the holder; on the board, `when`) and kind; and this turn's "During this turn, …" effects of played cards (`continuous::this_turn`, M8 12: each a `playCard` of this turn marks with a `duringThisTurn` `choose` change, written as the step ran; its player holds it, no holder) | The cost queries above, HP, the damage order's queries below, Prizes owed |
| Prizes owed (`engine::continuous::prizes_owed(s, pokemon)`, M8 03) | The Pokémon as it is just before the check ladder moves it: 1, 2 for a Pokémon ex, 3 for a Mega Pokémon ex (its top card's Rule Box), changed by the Prize-card modifiers in force that apply to it whose condition matches how it was Knocked Out (`knocked_out_by_attack_damage`, by the opponent; an attacker filter reads the attacker's top card as it attacked); a set wins, else the changes add up, not below 0 | The check ladder's `takePrizes` count (every Pokémon Knocked Out is read before any leaves play) |
| Damage order (`engine::damage::steps`, `continuous::damage_done`, `damage_taken`, `weakness`, `resistance`, `attack_damage_prevented`, `attack_effects_prevented`, M8 02) | The modifiers in force (as for HP): damage done on the attacker (an attack's own only for it; one targeting the opponent's Active for its holder's attacks to that Pokémon), this turn's `more_damage_this_turn`, the Defending Pokémon's Weakness and Resistance (printed, or the first modifier that changes it), damage taken, prevention of damage (from the opponent's attacks, or from any) and of attacks' effects | An attack's damage (`docs/engine.md`, Modifiers), self-damage, Special Conditions from attacks; lockouts on the Defending Pokémon read prevention on the board just before the attack (folded again from the start, only when some card in the game can prevent effects) |
| HP (`engine::continuous::hp(s, bottom)`, M8 01) | The top card's printed HP, then the HP modifiers that apply to the Pokémon ("gets +20 HP"): a set value wins (the lowest), else the changes add up, not below 0; none for a Pokémon with no HP (the placeholder) | Knock Outs in the check ladder, after an action and at Checkup |
| Second attack (`engine::continuous::second_attack(s, bottom)`, turn `second_attack_open`, M8 07) | The `attack` actions of this turn by the player (exactly one), its Pokémon still the Active, and a modifier in force that applies to it (Festival Lead, while `Condition::StadiumInPlay("Festival Grounds")`: a Stadium of that name in play) | After an attack: the turn's commands (its attacks and `EndTurn`, else `AlreadyAttacked`) or the end of the turn |
| Has Ability (`engine::effect::ability`, `continuous::ability_removed`, M6b 04) | The top card's Ability less one removed by restrictions that work: Ability removal is worked out first (`continuous::ability_removal`, a remover works unless a remover that works removes it; a cycle stops the session with `Unsupported` before the player's commands) | Using an Ability (`AbilitiesRemoved`, `KnockOutAbilityLost`), an Ability's continuous effects |
| Restrictions (`ContinuousKind::Restriction`, M6b 04) | The continuous effects of both players' public boards (the Stadium, each Pokémon in play's Ability not removed, attached Tools and Energy): "has no Abilities" (with an exception by name), Damp's "lose any Ability that requires the Pokémon to Knock Out itself", "can't play ACE SPEC cards" (on a player), "recovers from and can't be affected by Special Conditions". Lockouts from the history are their own row | Command legality (`AbilitiesRemoved`, `KnockOutAbilityLost`, `AceSpecRestricted`); Special Conditions removed at the end of an action and not given (Festival Grounds) |
| Lockouts (`engine::lockout::lockouts`, M6b 05; history helpers `stack_before`, `stayed_active_since`) | The player's own attack two global turns back and the opponent's one back, each with the attacking Pokémon's top card then; their card files' lockout steps; on a Pokémon, kept while it has stayed in the Active Spot since (no switch of its owner's Active, no card put onto it or moved off it: moving to the Bench, evolving or devolving ends it) | "Can't use Mega Brave during your next turn" (`AttackLockedOut`), the opponent's "the Defending Pokémon can't attack / retreat" (`AttackLockedOut`, `RetreatLockedOut`), "can't play Item cards" (`ItemsLockedOut`); the solver's Can attack; the position key |
| Prizes remaining (`prizes_remaining`) | `PlayerState.prizes` | Lillie's Determination (8 cards with exactly 6 left, M4 07) |
| Unseen cards (`unseen(state, deck, player)`) | The player's deck at the start less every known instance of theirs (known top and bottom cards are known instances until a shuffle or a whole-deck search returns them to the pool; a search adds them to the deck it works out from the unseen cards, M6a 21) | A search with unknown prizes: the `Prizes` chance's pool (M4 18, `docs/engine.md`) |
| Has seen their deck (`hasSeenDeck(player, turn)`) | Any `lookAtDeck` by that player so far (the engine writes one for every search of the deck, M4 05; the importer for every whole-deck search, one that finds nothing included, M5 01). Not a look at the top N, nor the opponent looking at their deck (no `lookAtDeck` is written for either) | Analysis: from then on the player knows their prizes (`docs/live-import.md`); replay knowledge |
| Replay knowledge (`knowledge(record, node, viewer)`, `knowledge.rs`, M5 01) | The record folded at the node (what it holds) and the viewer's projection folded there (what they saw), plus `hasSeenDeck` | The replay view's board (`docs/replay-viewer.md`, Knowledge): `Knowledge.players[p].prizes`, each prize with its print where the viewer knew it: their own all face up from their first deck search (as far as the record knows them), the opponent's only where revealed. A player record answers only for its own player. Tickets M5 02–04 add the deck groups and Both players as fields |
| Prize candidates (`own_deck`, `knowledge/own_deck.rs`, M5 02) | The player's decklist less every other card of theirs they know (their prizes don't count until their first deck search, then the ones the record knows do); per print, the cards they saw go into the deck pool since their prizes were set, less one for each card of that print they saw leave the pool (it may have been the known one; an unseen one: one of every print) | Replay knowledge, `SideKnowledge.own_deck` for the viewer's side: "Known in your deck" (must be in the pool), "Not seen yet" (could be prizes, before the first search) and the split ("in your deck", "in your prizes"). From the first search the pool is all known (the known top and bottom cards rejoin it at each whole-deck search, M6a 21, so they count in Known in your deck from then on); prizes the record left unknown count in Known in your deck (`unnamed_prizes` of them: seen, but the record can't say which), never Not seen yet. Analysis later |
| Prize weights (`PrizeWeights`, `knowledge/own_deck.rs`, M6 30) | Before the first deck search, per print the player saw go back into the deck pool since their prizes were set: the weight of each count of it prized (n choose k for its n unseen copies when it went in; each draw of it from the pool times n − k; a prize of it taken and seen times k, shifted down one). Every other print's weights are n choose k; a split of the prizes weighs the product | The engine's chances over the unknown deck (draws, the first search's `Prizes`) and the solver's position keys; never on the board |
| In their deck or hand (`opponent_deck`, `knowledge/opponent_deck.rs`, M5 03) | The viewer's record (an all-seeing one projected) walked change by change: the opponent's cards the viewer knew going into their deck pool, plus their face-up hand cards; less one of a print each time a card of theirs turns known out of their deck, hand or a face-down zone, if it left the pool after that pool card went in (a card shown from their hand counts as leaving as late as their newest unknown hand card, since the record picks which one it was) | Replay knowledge, `SideKnowledge.opponent_deck` on a single viewer's opponent's side (set by the WASM `knowledge`), by print: a record holds settled prints. Their draws don't clear it |
| Seen this game (`opponent_deck`, M5 03) | Per print, the most of the opponent's cards known at any one node: their known instances anywhere plus the In their deck or hand pool cards | Replay knowledge, `OpponentDeck.seen_this_game`: the opponent's deck view |
| Rule Box (`Card::rule_box`, card data) | The card's tags (ex, Mega ex) | Poké Pad's filter (M4 05), Prize cards given up |

## Worked examples

IDs are numbered for readability (player 0's cards 1–99, player 1's 101+); the format only
needs them unique. Changes that a reader can infer are still written out, because changes
are the truth.

### 1. Opening setup (solver, `"all"`)

Going first with a single Basic in hand; prizes known because the record is all-seeing.

```jsonc
{ "format": "porytools-game", "version": 1, "viewpoint": "all", "source": "solver",
  "players": [{ "decklist": [["PRE-9", 4], /* … 60 cards */] }, {}],
  "start": { "players": [{ "deck": { "count": 60, "contents": [/* the decklist */] } },
                         { "deck": { "count": 0 } }] },
  "nodes": [
    { "action": { "type": "chooseFirst", "player": 0, "first": 0, "changes": [] } },
    { "action": { "type": "openingHand", "player": 0, "changes": [
      { "type": "draw", "player": 0, "cards": [
        { "id": 1, "card": "PRE-9" }, { "id": 2, "card": "30C-126" }, { "id": 3, "card": "MEE-1" },
        { "id": 4, "card": "MEE-1" }, { "id": 5, "card": "PRE-10" }, { "id": 6, "card": "ASC-192" },
        { "id": 7, "card": "PRE-108" } ] } ] } },
    { "action": { "type": "placeStart", "player": 0, "changes": [
      { "type": "move", "cards": [1], "to": { "zone": "active" } } ] } },
    { "action": { "type": "setPrizes", "player": 0, "changes": [
      { "type": "fromDeck", "player": 0, "to": { "zone": "prizes" }, "cards": [
        { "id": 8, "card": "TWM-14" }, { "id": 9, "card": "PRE-9" }, { "id": 10, "card": "ASC-184" },
        { "id": 11, "card": "MEE-1" }, { "id": 12, "card": "TWM-15" }, { "id": 13, "card": "SFA-61" } ] } ] } },
    { "action": { "type": "revealStart", "changes": [
      { "type": "reveal", "cards": { "1": "PRE-9" }, "to": "all" } ] } }
  ] }
```

Projecting this to player 0 turns the six prizes into `{ "id": 8 }` … `{ "id": 13 }`, and
the opponent side stays empty: a goldfish.

### 2. Turn 1 with a branch (solver, `"all"`)

Continuing example 1. The main line plays Poké Pad for Applin; a labeled branch from the
same node plays Lillie's Determination instead (it can't, going first: no Supporter on turn
1, so the engine's lint would flag that branch, but the fold still applies it).

```jsonc
    { "action": { "type": "startTurn", "player": 0, "changes": [
      { "type": "draw", "player": 0, "cards": [{ "id": 14, "card": "TWM-14" }] } ] } },
    // node 6: main line
    { "action": { "type": "playCard", "player": 0, "card": 2, "changes": [
      { "type": "move", "cards": [2], "to": { "zone": "pending" } },
      { "type": "fromDeck", "player": 0, "seen": "all", "to": { "zone": "hand" },
        "cards": [{ "id": 15, "card": "PRE-9" }] },
      { "type": "shuffle", "player": 0 },
      { "type": "move", "cards": [2], "to": { "zone": "discard" } } ] } },
    { "action": { "type": "playBasic", "player": 0, "card": 15, "changes": [
      { "type": "move", "cards": [15], "to": { "zone": "bench" } } ] } },
    { "action": { "type": "attachEnergy", "player": 0, "card": 3, "onto": 15, "changes": [
      { "type": "move", "cards": [3], "to": { "zone": "attached", "on": 15 } } ] } },
    { "action": { "type": "endTurn", "player": 0, "changes": [] } },
    // branch from node 5 (startTurn): first child of node 5 is node 6, this is the second
    { "parent": 5, "label": "Lillie's Determination", "action": {
      "type": "playCard", "player": 0, "card": 6, "changes": [ /* … */ ] } }
```

### 3. A real PTCG Live game (import, viewpoint = you)

From the owner's game (log pasted 2026-11-24, usernames dropped). The interesting parts:

**Setup.** Prizes are never logged, so `setPrizes` is `inferred`. The opponent's opening hand
is seven unknown instances; their face-down Active is one of them, revealed as Budew.

```jsonc
    { "action": { "type": "openingCoinFlip", "caller": 1, "call": "tails", "winner": 0, "changes": [] } },
    { "action": { "type": "chooseFirst", "player": 0, "first": 0, "changes": [] } },
    { "action": { "type": "openingHand", "player": 1, "changes": [
      { "type": "draw", "player": 1, "cards": [{ "id": 101 }, { "id": 102 }, { "id": 103 },
        { "id": 104 }, { "id": 105 }, { "id": 106 }, { "id": 107 }] } ] } },
    { "action": { "type": "openingHand", "player": 0, "changes": [
      { "type": "draw", "player": 0, "cards": [{ "id": 1, "card": "POR-81" }, { "id": 2, "card": "MEG-119" },
        { "id": 3, "card": "PRE-10" }, { "id": 4, "card": "TEF-23" }, { "id": 5, "card": "MEG-130" },
        { "id": 6, "card": "WHT-80" }, { "id": 7, "card": "PRE-10" }] } ] } },
    { "action": { "type": "placeStart", "player": 1, "changes": [
      { "type": "move", "cards": [101], "to": { "zone": "active" } } ] } },
    { "action": { "type": "placeStart", "player": 0, "changes": [
      { "type": "move", "cards": [4], "to": { "zone": "active" } } ] } },
    { "action": { "type": "setPrizes", "player": 0, "flag": "inferred", "changes": [
      { "type": "fromDeck", "player": 0, "to": { "zone": "prizes" },
        "cards": [{ "id": 8 }, { "id": 9 }, { "id": 10 }, { "id": 11 }, { "id": 12 }, { "id": 13 }] } ] } },
    { "action": { "type": "setPrizes", "player": 1, "flag": "inferred", "changes": [ /* 108–113 */ ] } },
    { "action": { "type": "revealStart", "changes": [
      { "type": "reveal", "cards": { "101": "ASC-16" }, "to": "all" } ] } }
```

**Opponent's turn 1.** Hidden draws stay unknown. Playing a card reveals one of the
unknown hand cards (they can't be told apart, so this isn't a guess). Dunsparce has two
cards in Standard with different text and never attacked, so the import asks which print it
was (settled as PRE-79 in the fixture). Itchy Pollen's Item lock
isn't in the log at all, and it doesn't need to be: `items_locked` finds Budew's attack in
the history.

```jsonc
    { "action": { "type": "startTurn", "player": 1, "changes": [
      { "type": "draw", "player": 1, "cards": [{ "id": 114 }] } ] } },
    { "action": { "type": "playCard", "player": 1, "card": 102, "changes": [
      { "type": "reveal", "cards": { "102": "ASC-184" }, "to": "all" },
      { "type": "move", "cards": [102], "to": { "zone": "pending" } },
      { "type": "fromDeck", "player": 1, "to": { "zone": "bench" },
        "cards": [{ "id": 115, "card": "ASC-158" }, { "id": 116, "card": "ASC-158" }] },
      { "type": "shuffle", "player": 1 },
      { "type": "move", "cards": [102], "to": { "zone": "discard" } } ] } },
    { "action": { "type": "playCard", "player": 1, "card": 103, "changes": [
      { "type": "reveal", "cards": { "103": "30C-126" }, "to": "all" },
      { "type": "move", "cards": [103], "to": { "zone": "pending" } },
      { "type": "fromDeck", "player": 1, "to": { "zone": "hand" },
        "cards": [{ "id": 117, "card": "PRE-79" }] },   // print settled by the player
      { "type": "shuffle", "player": 1 },
      { "type": "move", "cards": [103], "to": { "zone": "discard" } } ] } },
    { "action": { "type": "playBasic", "player": 1, "card": 117, "changes": [
      { "type": "move", "cards": [117], "to": { "zone": "bench" } } ] } },
    { "action": { "type": "attachEnergy", "player": 1, "card": 104, "onto": 115, "changes": [
      { "type": "reveal", "cards": { "104": "MEE-2" }, "to": "all" },
      { "type": "move", "cards": [104], "to": { "zone": "attached", "on": 115 } } ] } },
    { "action": { "type": "attack", "player": 1, "pokemon": 101, "attack": 0, "changes": [   // Itchy Pollen
      { "type": "damage", "pokemon": 4, "amount": 10 } ] } },
    { "action": { "type": "endTurn", "player": 1, "flag": "inferred", "changes": [] } }
```

**Ambiguity, their turn 2.** "Evolved Dreepy to Drakloak on the Bench" with two Dreepy that
can evolve, one holding Fire Energy. The log doesn't say which, but a later constraint
settles it, so the importer needn't ask: on their turn 3 the Drakloak promoted after the retreat
must hold Fire + Psychic to pay for Phantom Dive, so it was the Fire one. (Your Boss's
Orders on your turn 3 then pulls up one of two identical Dreepy: not a guess.)

```jsonc
    { "action": { "type": "evolve", "player": 1, "card": 124, "onto": 115, "changes": [
      { "type": "move", "cards": [124], "to": { "zone": "stack", "on": 115 } } ] } }
```

**Their turn 3: Phantom Dive and a Live text bug.** The log says "put 6 damage counters on
*Turkey5132's* Rellor", but Phantom Dive only places counters on the opponent's Bench, and
Rellor is yours. Facts beat text: the importer resolves the target by what the attack can
hit. Dipplin's KO discard list leaves out Dipplin itself, which is `inferred`. Prizes go to a
hand the viewer can't see, so the prize cards stay unknown.

```jsonc
    { "action": { "type": "attack", "player": 1, "pokemon": 115, "attack": 1, "changes": [   // Phantom Dive
      { "type": "damage", "pokemon": 15, "amount": 200 },
      { "type": "counters", "pokemon": 4, "count": 6 } ] } },
    { "action": { "type": "knockOut", "pokemon": 15, "changes": [
      { "type": "move", "cards": [14, 15], "to": { "zone": "discard" } },
      { "type": "move", "cards": [3], "to": { "zone": "discard" }, "flag": "inferred" } ] } },
    { "action": { "type": "knockOut", "pokemon": 4, "changes": [
      { "type": "move", "cards": [4], "to": { "zone": "discard" } } ] } },
    { "action": { "type": "takePrizes", "player": 1, "count": 2, "changes": [
      { "type": "move", "cards": [108, 109], "to": { "zone": "hand" } } ] } },
    { "action": { "type": "endGame", "winner": 1, "reason": "noPokemon", "changes": [] } }
```

### What a Live import needs

Moved to `docs/live-import.md` (M3.5).

## Implementation

- `solver/src/game/`: `record` (record, nodes, tree paths), `action` (actions, changes,
  locations), `state`, `fold` (fold, `check` over all branches), `project`. serde with
  internally tagged enums (`"type"`, `"zone"`) and camelCase; TS types generated with
  ts-rs into `web/src/game/types/` on `cargo test`.
- WASM exports `fold(record, node?)` (default: the end of the main line), `check(record)`,
  `knowledge(record, node?, viewer)` (default: the start; M5),
  `project(record, player)`, JSON in and out; `web/src/game/solver.ts` wraps them.
- Fixtures (`solver/tests/fixtures/`): examples 1–2 as one record (`solver-opening.json`),
  the owner's full Live game (`ptcgl-game.json`), and the engine against the passive
  opponent with a fixed seed, from the setup through an evolution and a retreat to a first
  attack (`engine-sample.json`,
  rewritten by `cargo test`; CI checks it's current). Tests check they round-trip to the
  same JSON, fold with no consistency errors, project, and end in the logged position.
- Queries live in `queries.rs`. The first is `has_seen_deck` (M3.5); the rest come with the
  rules engine (M4), which is their first user.
