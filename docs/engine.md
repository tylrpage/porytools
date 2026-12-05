# Game engine

The rules of the Pokémon TCG as code: which commands are legal in a state, and what they
do. Its purpose is to let the solver enumerate every legal line of a turn and price its
chance steps, for analysis in the replay view ([ADR 0003](adr/0003-analysis-not-explore.md));
rules work follows what analysis of real turns needs. Card tests and later the importer's
card knowledge use it too. Designed with the owner on 2026-11-25/26 (`/grill-with-docs`);
terms are in `GLOSSARY.md`. The record format it writes is
`docs/game-format.md`; the solver on top of it is `docs/solver.md`.

## Decisions

| Topic | Decision |
|---|---|
| Scope | The **full two-player rules** from the start, built in layers: (1) setup and mulligans, (2) your turn (play, attach, evolve, retreat, once-per-turn, evolution timing, attack costs), (3) attacks, damage, Weakness/Resistance, KOs, prizes, (4) Checkup, Special Conditions, win and lose. The solver needs only 1–2 plus attack costs. |
| Rules authority | The official rulebook and rulings. Where PTCG Live behaves differently, the engine follows the official rules and the difference goes in `docs/live-differences.md` (the importer still reads Live's behaviour). The owner rules on anything unclear. |
| One mutation path | The engine never changes state itself. It turns a command into record **actions with changes**, and the fold (`solver/src/game/fold.rs`) applies them. Engine output is therefore always a valid, viewable record. |
| One implementation | The solver, card tests and the test board run the same engine over the fold's state + history. No second, compact rules implementation. Solver-specific caches (per-turn summaries, transposition keys) live in the solver, not in the engine; the engine's queries stay plain. |
| Hidden information | The engine runs on any viewpoint. Chance outcomes come from what the acting player could get (decklist minus every known card, prizes unknown). Unknown opponent cards stay unknown until a cheat names them. |
| Opponent | No special goldfish mode: the engine always plays the real rules. A solver run from a decklist alone uses a **passive opponent** (below). |
| Effects | A Rust DSL, one file per card ([ADR 0002](adr/0002-card-effects-as-rust.md)). |

## Commands, choices, chance

- A **command** is what a player asks the engine to do: play this card, attach this Energy
  to that Pokémon, evolve, retreat, use an Ability, attack with position 2, end the turn.
  One command resolves into one or more record actions (an attack can also yield
  `knockOut`, `takePrizes`, `promote`).
- A **choice** is what the engine asks for partway through: its candidates, who chooses,
  and how many (min–max). "Choose up to 2 Basic Pokémon from your deck", "choose 2 cards to
  discard", "choose a Benched Pokémon", "you may…", the order of simultaneous triggers.
- A **chance** step has a random outcome: a draw, a coin flip, a prize taken, a reveal or
  look (Metang's Metal Maker looks at the top 4). Every chance step lists its possible
  outcomes, so it can be resolved **randomly** or **called** (the driver names the outcome:
  a line tree's branch, a card test; never a word in the UI) with one mechanism. New cards add outcomes, not new mechanisms.

Whoever drives the engine answers choices and chance: the solver's policy or search, a
test, the test board, or (later) the importer. A called outcome is stored as an ordinary
change on a node marked `called`; its probability is a query over what the player knew,
never stored. Only outcomes that are still possible can be called.

## The loop

After Pichu's resolver (the owner's earlier C# engine, `tylrpage/ptcg-pichu`):

1. **Legal commands: generate, then check.** Candidate commands are built from the state
   and filtered through the same check that runs on submit. Every rejected candidate has a
   **reason** (`SupporterAlreadyPlayed`, `BenchFull`, `FirstTurnGoingFirst`, …), for tests
   and debugging.
2. **Step queue.** A command queues steps; a step produces changes (applied by the fold)
   and may queue more steps at the front, so complex effects build on simple ones. Steps
   are **plain data**, so an in-progress effect can be cloned (the solver branches at a
   choice) and held between clicks (the test board). Card effects compile to steps, not closures.
3. **Pause** at a choice or chance step until the driver answers.
4. **Check ladder** when the queue is empty, rerun until nothing fires (the rulebook's
   checks between actions):
   1. "Before Knock Out" effects (they can still save a Pokémon).
   2. Knock Outs: every Pokémon with damage at least its HP, on both sides.
   3. Prizes owed: each player takes theirs. The order changes nothing, because the win
      check comes after both.
   4. Win/lose. A player wins by taking their last Prize card, or when the opponent has
      no Pokémon to promote. If both win at once, the one who wins in both ways wins; if not, it's a
      tie (`endGame` with no winner; the tiebreaker game is a new record).
   5. Limits: a Bench above its size, or a Pokémon with more Tools than allowed (after the
      Stadium or effect that raised the limit is gone), discards down to the limit; the
      owner chooses which.
   6. Promote a new Active wherever one is missing. When both players must, the player
      whose turn would be next promotes first (owner ruling).
5. The **engine session** (fold state + step queue + pending choice) is not part of the
   record. A record gets an action only once it is complete: a half-played Ultra Ball lives
   only in the session. Cards in the middle of an effect (the top 4 that Metang's Metal
   Maker looks at, a revealed hand) sit in a **pending** area of the session, visible to
   the players who may see them, until the effect puts them somewhere.
6. **Step limit**: an effect that queues more than a fixed number of steps (Live uses 1,000
   per command) stops with an error instead of looping forever.

Randomness is seeded and deterministic (as Pichu's `TinyRNG`), for reproducible tests and
solver samples.

### The session in code

`solver/src/engine/` (M4 02, turns in 03). `Session::new_game(cards, decklist, opponent, seed)` starts an
all-seeing record from a decklist against the passive opponent (or a second decklist);
`Session::new_game_from_your_view(cards, decklist, seed)` starts one from player 0's view
against the passive opponent (setup odds: node 0 of a new record);
`Session::at(cards, record, node, passive, seed)` opens any node (new actions extend the
main line from its end, or start a branch anywhere else). The session runs steps until it
has to wait, and `pause()` says for what:
- `Choice` (who, what kind, options, min–max): `answer(picks)`.
- `Chance` (a coin flip, N cards from a deck with the pool they could be, or which unseen
  cards are a search's unknown prizes): `roll()` (seeded) or `call(outcome)`;
  `Chance::probability(outcome)`. Cards the viewer can't know (the passive opponent's)
  are drawn as unknown instances without a pause. A draw from a deck with known top or
  bottom cards (M5 05) takes the known top cards first, then the pool, then the known
  bottom cards from the top down; only the pool's part is a chance (N is the cards it
  gives), and a draw of known cards alone doesn't pause. A shuffle returns them all to the
  pool. A draw from the player's own deck when its contents aren't known is a chance too
  ("Draws from an unknown deck" below; M6 ticket 01): its `unknown` (`UnknownDeck`) holds
  Known in your deck and the deck's size, the rest of the pool being Not seen yet. The
  session reads `own_deck` with the action in progress included, so cards an effect just
  shuffled back count before its draw.
- `Commands(player)`: `legal_commands()` lists the generated candidates, each with its
  check's verdict; `submit(command)` runs one.
- `Ended` (the game is over: `State::result`), or `Stopped(error)`, e.g. the step limit.
Every rejection (a command, an answer, a called outcome) is a `Reason` and writes nothing.
The setup runs straight on into turn 1; there is no pause between them.

### Setup

The rulebook's order, from two decks to the start of turn 1:
1. **Coin flip.** Player 0 (the decklist's player) calls it; the winner chooses who goes
   first. (The rulebook doesn't say who calls; owner ruling, 2026-11-28.)
2. **Opening hands**, 7 each. A player with no Basic Pokémon mulligans (reveal, shuffle back,
   draw 7) until they have one.
3. **Place** a Basic face down as the Active and up to the Bench limit face down on the
   Bench (the `PlaceStart` command: `NoActive`, `NotBasic`, `NotInHand`, `BenchFull`).
4. **Prizes**, 6 each.
5. **Extra draws**: a player whose opponent took more mulligans may draw up to that many
   (a choice of how many). The cards stay in hand: Basics drawn this way can't be Benched
   during the setup, only on the player's turn (owner ruling, 2026-11-28).
6. **Reveal** both players' Pokémon.
What comes next is worked out from the history, so a session opened at any setup node goes
on from there. The passive opponent never mulligans (their hand is unknown) and their
placing is automatic: the placeholder Pokémon to the Active Spot, nothing on the Bench.

### Turns

Rules layer 2 so far (M4 03–05, `solver/src/engine/turn.rs`, card effects in `effect.rs`),
worked out from the history like the setup:
- **Start of turn**: `startTurn` with the draw for turn; both players draw on their first
  turn. A player with no card to draw loses: `startTurn` with no draw, then `endGame`
  (`deckOut`).
- **Commands** (`Commands(player)`):
  - `PlayBasic(card)`: a Basic from the hand onto the Bench (`NotInHand`, `NotBasic`,
    `BenchFull` at the `bench_limit` query).
  - `AttachEnergy(card, onto)`: the turn's one Energy attachment from the hand, onto one of
    the player's Pokémon in play (`NotInHand`, `NotEnergy`, `NotInPlay`,
    `EnergyAlreadyAttached` from the `energy_attached_this_turn` query).
  - `Evolve(card, onto)`: an Evolution card from the hand onto one of the player's Pokémon
    in play whose top card it evolves from, by name (Stage 1 onto the Basic, Stage 2 onto
    the Stage 1): `NotInHand`, `NotInPlay`, `DoesNotEvolveFrom`, `FirstTurn` (global turns
    1 and 2: either player's first turn), `PutIntoPlayThisTurn` (the `entered_play_turn`
    query), `EvolvedThisTurn` (`last_evolved_turn`). One `move` onto the stack; the record
    names the Pokémon by its bottom card. The fold keeps its Energy, Tools and damage and
    clears its Special Conditions.
  - `Retreat(to)`: the turn's one retreat (`retreated_this_turn`; switching by an effect
    doesn't count). The Active's Retreat Cost is its top card's printed cost, paid by
    discarding that many Basic Energy attached to it (Special Energy provides nothing yet,
    as for attack costs). With more Energy than the cost, a `RetreatCost` choice of which
    (min = max = the cost); with just enough or a cost of 0, no choice. Then the Benched
    Pokémon `to` becomes the Active: one `move` of the Energy to the discard pile, then a
    `switch`, as the importer writes it; the fold clears the retreated Pokémon's Special
    Conditions. Offered once per Benched Pokémon, so not at all with an empty Bench
    (`NoActive`, `NotOnBench`, `Asleep`, `Paralyzed`, `AlreadyRetreated`,
    `RetreatCostNotMet`). A Confused Active can retreat.
  - `Attack(position)`: the Active's attack by position on its top card (`NotAnOption`,
    `FirstTurnGoingFirst` on global turn 1, `Asleep`, `Paralyzed`, `AttackUnsupported` for
    an attack with text that its card file doesn't give, or with damage other than a flat
    number, `AttackCostNotMet`). M4 13: a Confused attacker flips a coin first (a chance,
    rolled or called; a `coinFlip` change in the `attack` action): tails, the attack does
    nothing else and the Pokémon puts 3 damage counters on itself (a `counters` change, so
    no Weakness or Resistance), and the turn still ends. Then the printed damage is placed
    and the attack's text (its card file's script) runs, in the same `attack` action. The cost is paid from the Active's attached Energy: each typed
    symbol by an Energy of that type, {C} by any left over. A Basic Energy provides one of
    its type; Special Energy provides nothing yet. The damage is one `damage` change onto
    the opponent's Active: the printed base damage, ×2 when the Defending Pokémon's top card
    has Weakness to one of the attacker's types, then −30 for Resistance, not below 0 (0
    writes no change). The other steps of the damage order (Modifiers, below) come in M8,
    as do Knock Outs (the placeholder, with no Weakness or Resistance, is never Knocked Out).
    Attacking ends the turn: the engine writes the `endTurn`.
  - `PlayCard(card)`: a Trainer from the hand. An Item or Supporter is one `playCard`
    action: the card moves to pending, its card file's script's costs and then its steps run
    (pausing at choices and chance), and it moves to the discard pile; without a card file
    it does just the two moves (blank, M4 16). Offered for each Trainer in the hand
    (`NotInHand`, `NotATrainer`, `ConditionNotMet` when a cost can't be paid,
    `WouldHaveNoEffect` when what both players see shows it would do nothing, below). A
    Supporter also gets `FirstTurnGoingFirst` on global turn 1 and `SupporterAlreadyPlayed`
    from the `supporter_played_this_turn` query (M4 07), with a card file or not. M4 16, no
    Tool or Stadium has an effect yet: a **Tool** attaches to one of the player's Pokémon
    with room for one (the `tool_limit` query, 1; an `InPlay` choice when more than one
    has room, the Active first; `NoRoomForTool` when none has), one `playCard` with a
    `move` to `attached`. A **Stadium** goes into the Stadium spot, and the one it replaces
    to its owner's discard pile, one `playCard` with those two `move`s, as the importer
    writes it (`StadiumAlreadyPlayed` from the `stadium_played_this_turn` query,
    `SameStadiumInPlay` while one with the same name is in play). Neither has a
    first-turn rule.
  - `UseAbility(pokemon)` (M4 10): the activated Ability of the top card of one of the
    player's Pokémon in play (any card of it; the record names it by its bottom card), from
    its card file. One `useAbility` action holding its script's changes. Offered for each
    Pokémon in play whose top card has an Ability (`NotInPlay`, `NoAbility`,
    `AbilityUnsupported` when its card file doesn't give it (M4 16), `AbilityAlreadyUsed` for "once
    during your turn" from the `abilities_used_this_turn` query, then the script's
    `ConditionNotMet` / `WouldHaveNoEffect` as for a played card). A triggered Ability is
    offered with `TriggeredAbility`: it isn't used by a command.
  - `EndTurn`.
- **The passive opponent's turn**: `startTurn` with an unknown draw, then `endTurn`, with no
  pause.
- **Promote** (M4 10, the check ladder's last rung so far): after any action, a player with
  no Active (Dudunsparce shuffled itself into the deck) promotes a Benched Pokémon: a
  `Promote` choice with 2 or more, none with one; one `promote` action with a `move` to the
  Active Spot, as the importer writes it. With nothing on the Bench they have no Pokémon in
  play and lose (`endGame`, `noPokemon`). When both players must, the player whose turn
  would be next goes first.
- **Triggers** (M4 11, `solver/src/engine/trigger.rs`): after an action, before the check
  ladder, the triggered Abilities it fired resolve. Which are waiting is worked out from the
  history: what the latest action that isn't a `useAbility` fired, less each one used since
  and each one declined (a declined "may" leaves no action, so it's kept in the engine
  session, as declined mulligan draws are), and less any that can't be used now (its limits
  and the card rule on effects that would do nothing). A player with 2 or more waiting
  chooses which resolves first (a `TriggerOrder` choice, asked again while 2 or more are
  left); the turn player's resolve before the opponent's (kept as built, owner, 2026-11-29;
  Live orders them itself, `docs/live-differences.md`). One with "you may use this
  Ability" asks a `May` choice (the Pokémon as the one option; picking nothing declines);
  a yes, or a trigger with no "may", writes one `useAbility` with its script's changes, so
  only a yes counts toward the player's limits (owner, 2026-11-28). The only trigger so far
  is "when you play this Pokémon from your hand onto your Bench": a `playBasic`'s move of it
  to the Bench. An effect that puts it onto the Bench (Precious Trolley) and placing it in
  the setup never fire it: Last-Ditch Catch needs Meowth ex played from the hand onto the
  Bench, and Trolley puts it straight onto the Bench (owner, 2026-11-29).
- **Pokémon Checkup** (M4 14): after every `endTurn` (yours, the opponent's, the passive
  opponent's), before the next `startTurn`. The Special Conditions block, in the rulebook's
  order: Poisoned (1 damage counter), Burned (2 damage counters, then a coin flip: heads, it
  recovers), Asleep (a flip: heads, it wakes up), Paralyzed (it recovers at the Checkup after
  its owner's next turn, the `paralysis_ends` query: a Pokémon Paralyzed during its owner's
  own turn stays Paralyzed until the Checkup after their next turn). Within each condition,
  the Active of the player whose turn just ended goes first (both owner, 2026-11-29). Damage counters are `counters` changes (no
  Weakness or Resistance); each flip is a chance, rolled or called, written as a `coinFlip`
  and, on heads, a `condition` removal. All of it is one `checkup` action, written only when
  the block does something (a Confused Active alone writes none, like Live's log). No
  Knock Outs from Checkup (M6 14): after the block, every Pokémon with damage at least its
  printed HP is Knocked Out (`knockOut`: it and its attached cards to the discard pile), its
  owner's opponent takes the Prize cards owed (`takePrizes`: 1, 2 for a Pokémon ex, 3 for a
  Mega Pokémon ex), a player who took their last wins (`endGame`, both ways counted as in the
  check ladder), then promoting and "no Pokémon" as before. Prize cards are face down, so
  which are taken is chance; only prizes nobody at the table can see are taken so far (the
  opponent's in a record from your view, the passive opponent's), and taking known ones stops
  the engine (`Unsupported`). "At the end of your turn" effects (before
  Checkup) and "during Pokémon Checkup" effects (ordered around the block by the player whose
  turn is next) come with their cards.
- Not yet: the check ladder after an attack (Knock Outs, prizes), "before Knock Out"
  effects, HP changes, and taking prizes the taker knows (M8).

## Effect kinds

1. **One-shot**: Trainers, attack effects, on-play effects. A script of steps that pauses at
   choices and chance.
2. **Activated**: Abilities ("once during your turn"). A legal command while its condition
   query holds.
3. **Triggered**: "when you play this Pokémon from your hand onto your Bench", "when this
   Pokémon is Knocked Out", between turns. Fire on matching changes; when one player
   controls several at once, they choose the order (a choice). Cards underneath an evolved
   Pokémon never trigger; a trigger works from the hand, deck or discard only if its text
   says so.
4. **Continuous**: Tool +HP, Stadium rules, cost changes, "can't be affected by…". Never
   stored; worked out as queries over the table each time they matter (see **Modifiers**).
5. **Replacement / prevention**: "prevent all damage…", "instead of…". Hooks at fixed steps of
   the damage pipeline (below) and of a few other events (Knock Out, discard, moving a
   card: "put it into your hand instead of the discard pile").

### Trigger points

What a triggered or replacement effect can hook, as a checklist for the DSL:
- **Around a command**: before, during and after playing a Trainer (with an "attempt" step
  before, where it can be stopped), using an Ability, attacking, attaching Energy,
  evolving, retreating, using a Special Energy, and taking a Prize card.
- **Turn phases**: start of turn (before the draw, the draw, after the draw), end of turn,
  Checkup.
- **Changes on the table**: a Pokémon comes into play; moves within play (switch, retreat,
  promote); leaves play (Knocked Out, back to the hand or deck, discarded). These three are
  different events: moving within play never fires "leaves play". Also: cards discarded,
  damage taken, a Pokémon evolves or devolves, a card is revealed.

### Modifiers

Continuous effects come in a closed list of kinds, each changing one value: damage done,
damage taken, attack cost, Retreat Cost, HP, type, Weakness and Resistance, Prize cards
given up, turn limits, and where a moved card goes. Each modifier either **changes** the value
(+/−), **sets** it, or **ignores** something ("ignore Resistance"). When several apply:
- A **set** beats changes ("no Retreat Cost" wins over "+1"). Values never go below 0.
- **Damage**, in the rulebook's order (Live matches it):
  1. Base damage, with the attack's own text ("+30 for each…").
  2. Effects on the attacking Pokémon ("during your next turn, this Pokémon's attacks do 40
     more damage"): sets, then reductions, then boosts; not below 0.
  3. Weakness (×2), then 4. Resistance (−30). Attack effects can ignore either.
  5. Effects on the Defending Pokémon ("takes 30 less damage"): boosts, then reductions,
     then sets. "This attack's damage isn't affected by effects on your opponent's
     Pokémon" skips this step, not Weakness.
  6. Prevention ("prevent all damage done to this Pokémon by attacks") last, then 0 or less
     means no damage counters.
  Damage counters placed by an effect ("put 6 damage counters") skip all of this.

### Turn limits

"One Supporter per turn", one manual Energy attachment, one retreat, a Bench of 5 and one Tool
per Pokémon are **limits**: a query that starts at the rule's number and that modifiers can
change or set (Area Zero Underdepths raises the Bench to 8). The count so far comes from
the history. "Take another turn" belongs to the same family.

### The turn and when effects end

A turn ends in this order:
1. "At the end of your turn" effects.
2. **Pokémon Checkup**: Special Conditions in the rulebook's order (Poisoned, Burned, Asleep,
   Paralyzed) as one block, plus any Ability or Trainer effect that happens during Checkup
   ("between turns"). The player whose turn is next decides the order of those effects
   around the Special Conditions block (a choice), but the block is never split.
3. Knock Outs from Checkup are checked after all of it (the check ladder).
4. The next player's turn: before the draw, the draw, after the draw.

An effect with a duration ("during your opponent's next turn", "until the end of your next
turn") ends at a named boundary: the end of a given turn, **before** or **after** its
Checkup. These are queries over the history (the spec's state and query registry), and each one
names its boundary. Live distinguishes 9 such end points.

### Pokémon in play

A Pokémon in play has one identity that survives evolving and devolving. Its Energy, Tools,
damage and effects stay with it. Each lasting effect on a Pokémon names what ends it (it
leaves play; it evolves; it moves to the Bench). Rules that end things:
- Evolving, devolving (owner, 2026-12-04) or moving to the Bench removes all Special Conditions (a card effect can say
  otherwise).
- Leaving play ends every effect on that Pokémon.
- Moving within play ends only effects whose text says so ("as long as this Pokémon is
  your Active Pokémon").

### Copied attacks

Metronome, Foul Play and Technical Machines run another card's attack steps with the
using Pokémon as the attacker. Attack effects are plain step data, so a card file can
point at another card's attack.

### Cross-check with PTCG Live

The outline above comes from the rulebook. It was cross-checked on 2026-11-28 against how
PTCG Live 1.44.0 plays (trigger timing, simultaneous triggers, order of continuous and
replacement effects) and, where the rulebook is silent, follows Live. Notes are in our own
words. Where Live differs from the rulebook, the row is in `docs/live-differences.md`.

### Playing a card whose effect would do nothing

Owner ruling: a card can't be played when
- the card's text sets a condition for playing it that isn't met (Ultra Ball needs 2
  other cards to discard), or
- what **both players can see** shows its effect would do nothing (Buddy-Buddy Poffin with
  a full Bench).

What only hidden cards could tell never stops a card: Poké Pad can be played with no
Pokémon left in the deck, because no player can see that from the table. So the check
reads only public information, never the deck's contents or the prizes; each rejection has
its reason (`ConditionNotMet`, from a card's `only_if` cost, M4 05; `WouldHaveNoEffect`,
M4 06, when every step of the card's effect would do nothing: a search of an empty deck or
onto a full Bench, a switch with an empty Bench; the shuffle that follows a search isn't
an effect of its own). Live has an event for an action that
"fizzled".

An empty deck is public (both players see its count), so a card whose effect searches or
looks at the deck can't be played when the deck is empty: Ultra Ball and Poké Pad give
`WouldHaveNoEffect` with 0 cards in the deck (owner, 2026-11-28; confirmed 2026-11-29).

## Card files

One Rust file per card under `solver/src/cards/<set>/`, keyed by the card's display print,
with the effect in a declarative DSL, any one-off hook, and its tests:

```rust
// Ultra Ball (30C-128): "You can use this card only if you discard 2 other cards from your
// hand. Search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle
// your deck."
card! {
    name: "Ultra Ball",
    print: "30C-128",
    review: Draft,
    item: only_if(discard(Hand, 2))
        .then(search(Deck, pokemon(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}
#[cfg(test)] mod tests { #[test] fn discards_the_2_chosen_cards_then_… () { … } }
```

The DSL (M4 05, `solver/src/cards/dsl.rs`) is a handful of plain functions that build the
engine's step data (`engine::Effect`), so a half-run effect stays cloneable:
- A **script** is steps run in order, joined with `.then(…)`. `only_if(step)` marks a
  **cost**: the card's text makes it a condition of playing the card, so the check fails
  with `ConditionNotMet` when it can't be paid, and doing it is part of playing the card.
- Steps so far: `discard(Hand, n)` (a `Discard` choice of exactly n other cards; no choice
  when the hand holds exactly n), `search(Deck, filter, up_to(n), Hand | Bench)` with
  `.reveal()` ("reveal it": `fromDeck` with `seen: all`; onto the Bench needs none, it's
  public), `shuffle_deck()`, and `switch_active()` (M4 06: a `Benched` choice of 1 Benched
  Pokémon, none when there's only one; one `switch`, and the fold clears the old Active's
  Special Conditions; it isn't the turn's retreat), and `switch_in_opponents_benched()`
  (M4 08, Boss's Orders: the same on the opponent's side, an `OpponentsBenched` choice for
  the player; `WouldHaveNoEffect` when the opponent has no Benched Pokémon, so never legal
  against the passive opponent; it is still listed in `legal_commands` with that verdict.
  Owner, 2026-11-29). M4 07 adds `shuffle_hand_into_deck()`
  (`toDeck` of the hand, without the pending card, then `shuffle`; with an empty hand just
  the `shuffle`) and `draw(n)` (a chance, rolled or called; as many as the deck has, if
  fewer), with `.instead(m, condition)` for "draw m cards instead" when the condition holds
  as the draw happens (`prizes_remaining(6)`: exactly 6 Prize cards left). Lillie's
  Determination would do nothing only with no other card in hand and an empty deck (owner,
  2026-11-28). M6a 04 adds `.each_player()` on both ("Each player shuffles their hand into
  their deck and draws 4 cards", Judge): your hand then your opponent's into their decks,
  each with its `shuffle`; then your draw (the chance), then theirs (unknown cards from the
  passive opponent's deck, a chance from one with a known deck). It does nothing only when
  neither player has a card to shuffle in, or neither deck a card to draw.
  M4 09 adds `evolve_skipping_stage_1()` (Rare Candy): the player chooses 1 of their Basic
  Pokémon in play (an `InPlay` choice, by bottom card; none with one option), then a Stage
  2 from the hand that evolves from it through a Stage 1 of that name in `cards.json` (an
  `Evolution` choice, one option per print; none with one), and one `move` onto its stack
  inside the `playCard`. The options are only Basics with a Stage 2 in hand that pass the
  evolving timing rules (`FirstTurn`, `PutIntoPlayThisTurn`, `EvolvedThisTurn`, shared with
  `Evolve`); with none the card can't be played (`ConditionNotMet`: the text's conditions,
  checked from the player's own view, hand included). The Pokémon then counts as evolved
  this turn (`last_evolved_turn`), keeps its Energy, Tools and damage, and recovers from
  Special Conditions.
- A Supporter's card file says `supporter: …` instead of `item: …`; a Pokémon's activated
  Ability says `ability: …` (M4 10), usually `once_per_turn(script)` for "Once during your
  turn" (each Pokémon once a turn; one that evolved or came into play since is a new
  Pokémon). M4 10 also adds `when(condition, step)` ("If …, …": the step runs only if the
  condition holds as its turn comes; it would do nothing when the public table shows the
  condition can't hold), `drew_any()` ("If you drew any cards in this way": an earlier step
  of this action drew a card; never with an empty deck), and
  `shuffle_this_pokemon_into_deck()` ("shuffle this Pokémon and all attached cards into your
  deck": one `toDeck` of its whole stack and attached cards, then `shuffle`; it leaves
  play, and a new Active is promoted if it was the Active). Dudunsparce's Run Away Draw
  can't be used with an empty deck (`WouldHaveNoEffect`, the card rule applied to Abilities),
  and the Active can use it with an empty Bench: its player then has no Pokémon in play and
  loses (owner, 2026-11-29).
  M4 13 adds **attack effects**: a Pokémon's card file gives each attack with text by its
  printed name, `attack "Poison Jab": script` (after its `ability:`, if it has one; a test
  checks the name is one of the card's attacks). The engine places the attack's damage
  first, then runs the script's steps in the `attack` action (coin flips: owner,
  2026-11-29, below); an attack's script has no
  costs or "would do nothing" check (an attack is legal whatever its effect does). Copied
  attacks and damage modifiers will use the same script, looked up by card and name. Steps:
  `opponents_active_is_now(Poisoned)` (or `Burned`, `Asleep`, `Confused`, `Paralyzed`: one
  `condition` change with `add`; the fold makes Asleep, Confused and Paralyzed replace each
  other, Poisoned and Burned stack), and `flip_a_coin().if_heads(step)` (a `CoinFlip`
  chance, rolled or called; one `coinFlip` change, then the step on heads).
  **Coin flips in an attack** (owner, 2026-11-29): a flip that changes the attack's damage
  ("If heads, this attack does 30 more damage", "If tails, this attack does nothing") comes
  before the damage; a flip for a side effect ("If heads, … is now Paralyzed") stays after
  it, as Zeraora's Shocking Knuckle does. Confusion's flip comes before the attack. The
  rule for when non-flat damage is built; only side-effect flips exist so far.
  M4 11 adds triggered Abilities: `.when_played_from_hand_to_bench()` on an `Ability`
  (Meowth ex: "when you play this Pokémon from your hand onto your Bench"), `.may()` ("you
  may use this Ability"), and `.only_one_per_turn_named(part)` ("You can't use more than 1
  Ability that has "Last-Ditch" in its name each turn": `NamedAbilityUsed`, from the
  `ability_uses_this_turn` query and the names of the cards that used them). Meowth ex's
  Last-Ditch Catch isn't offered with an empty deck (the search would do nothing), as for
  Dudunsparce. Also `supporter()` (a filter) and `any_number()` (a count: Precious Trolley's
  "any number of Basic Pokémon", up to the free Bench spaces).
- **Words for the test-only kit** (M6 35, owner 2026-12-03), each generic for real cards
  later: `draw_until(n)` ("Draw cards until you have n cards in your hand": n less the hand,
  the card being played not counted, as many as the deck has; it would do nothing with an
  empty deck or n other cards already in hand); `more_damage_this_turn(n)` ("During this
  turn, your Pokémon's attacks do n more damage to your opponent's Active Pokémon":
  nothing happens as it runs; step 2 of the damage order adds n for each `playCard` of the
  player's this turn whose card file has the step, before Weakness and Resistance, and only
  to an attack that does damage; several stack; Premium Power Pro's shape without its
  type); and `unclassified()`, test-only, an effect that does nothing and that no speed-up
  rule lists as safe (no real card file may use it). The solver counts `draw_until` as a
  draw for outs, and as reading the hand's size: like a shuffle-in, it keeps dominance
  pruning and inert cards off while it may be used.
- Filters: `pokemon()`, `basic_pokemon()`, `.without_rule_box()` (no Pokémon ex),
  `.hp_at_most(n)` (printed HP). Every property must hold. Night Stretcher adds
  `basic_energy()` and `.or(filter)` ("a Pokémon or a Basic Energy card": either passes;
  a property after `.or` panics as ambiguous). M6 21 adds `.of_type(Fighting)` (a Pokémon of
  that type, or an Energy that provides it: "a Basic Fighting Energy card or a Basic Fighting
  Pokémon", Fighting Gong), taking any type.
- **Words for Lunatone's Lunar Cycle** (M6 21), each generic: `provided(condition)` before
  the costs, a condition of playing the card or using the Ability (`ConditionNotMet` when it
  doesn't hold), with `in_play_named("Solrock")` ("if you have Solrock in play": a Pokémon of
  yours, Active or Benched, whose top card has that name); `.of(filter)` on a discard
  ("discard a Basic Fighting Energy card from your hand": the `Discard` choice offers only the
  cards that pass, none when exactly that many do, and as a cost it can't be paid without
  them); and `.only_one_per_turn_named("Lunar Cycle")` (M4 11's word: "You can't use more
  than 1 Lunar Cycle Ability each turn", so with two Lunatone in play still one a turn,
  owner 2026-12-02). Written `provided(in_play_named("Solrock")).only_if(discard(Hand,
  1).of(basic_energy().of_type(Fighting))).then(draw(3))`. The solver keeps both exact: a
  Pokémon whose name an effect reads in play is never skipped by dominance pruning or inert,
  and a discard's filter splits inert cards as a search's does (`solver/reach.rs`,
  `solver/inert.rs`).
- **A search of the discard pile** (Night Stretcher): `search(Discard, filter,
  exactly(n), Hand)`. The pile is public, so `exactly(n)` (min n, fewer only when the pile
  has fewer) and the `Search` choice's options are the cards themselves (`Pick::Card`, in
  pile order; no choice when every match must be taken); one `move` into the hand, no
  `lookAtDeck`. It would do nothing (`WouldHaveNoEffect`) when no card in the pile passes
  the filter. Only into the hand so far. Night Stretcher must take a card when one is
  eligible, takes it with no choice when there's only one, can't be played without a
  Pokémon or Basic Energy in the pile, and any Pokémon counts, Pokémon ex included (owner,
  2026-11-29; the card file stays a draft until reviewed on the test board).
- **Words from `card-gaps.md`** (2026-12-04), each tested with a test-only card
  (`cards/test_only/`, TEST-12 to TEST-19) and kept out of the line rules until a rule reads
  it (`rules::classified`: the card is "not considered"):
  - Filters `pokemon().of_stage(Stage1)` (or `Stage2`; `basic_pokemon()` is the Basic stage),
    `evolution_pokemon()` (Stage 1 or Stage 2), `energy()` (Basic or Special).
  - `discard(Hand, up_to(n))`: a `Discard` choice of 0 to n (a number still means exactly n).
    It would do nothing with no card in hand that passes its filter.
  - `draw(n).for_each(opponents_benched_pokemon())` (Morty's Conviction, counted as it draws;
    nothing to do with an empty Bench there) and `draw(n).for_each(card_discarded())` (Gwynn:
    the cards this action's earlier steps moved to the discard pile; nothing to do when no
    earlier discard can take a card).
  - `search(Discard, filter, up_to(n), Deck)` (Sacred Ash): a `toDeck` into the pool, then
    `shuffle_deck()`; "up to" may take none.
  - `attach(Discard, filter, Bench, onto)` (Wondrous Patch): a `Search` choice of the card,
    then a `Benched` choice of a Pokémon whose top card passes `onto` (none with one option);
    one `move` onto it. Not the turn's Energy attachment.
  - `devolve(filter)` (Strange Timepiece): an `InPlay` choice of an evolved Pokémon whose top
    card passes, then a `Devolve` choice of the card left on top; one `move` of the cards above
    it into the hand. The fold clears its Special Conditions (devolving, owner 2026-12-04), and
    it can't evolve again this turn (`DevolvedThisTurn`, the `devolved_this_turn` query).
  - `provided(opponent_has_prizes_at_most(3))`, `hand_to_bottom_of_deck(Opponents)` (a `toDeck`
    to the bottom, listed in hand order: shuffled, so no one knows it), `when(put_any_in_deck(),
    opponent_draws(3))` (Special Red Card).
  - `.when_played_from_hand_to_evolve()` (Kadabra's Psychic Draw): fires on an `evolve`, or on
    a card effect putting the card from the hand onto a Pokémon (Rare Candy, owner 2026-12-04).
  - Dawn and Hilda need no word: one `search(Deck, …, up_to(1), Hand).reveal()` per kind.
  The solver counts the Pokémon an `attach` or `devolve` filter reads in play as read in play
  (`names_read_in_play`), so dominance pruning never skips benching one.
- A search onto the Bench takes at most the free Bench spaces (`bench_limit`): Buddy-Buddy
  Poffin with 4 Benched Pokémon offers 1.
- A search writes `lookAtDeck` (the player sees their deck) and asks a `Search` choice
  among what it found, one option per copy, by print (`Pick::Print`: cards in the pool
  have no instance until they leave the deck). Finding nothing is always allowed: a search
  for cards with a property can fail even when the deck has some, because the deck is
  hidden. With nothing found there is no choice. When the session knows the deck's pool
  (an all-seeing game, a player-view record with all six prizes filled in, or any search
  after one that settled it), nothing is random here: the choice is among the pool, never a
  prized copy.
- **Unknown prizes** (M4 18, owner 2026-11-28). When the session doesn't know the pool (a
  player-view record with prizes not filled in, as projection or a Live import gives), the
  search starts with a `Prizes` chance: which `count` of the player's **unseen** cards (the
  `unseen` query: the decklist less every known card of theirs, in any zone) aren't in the
  deck. They are the unknown prizes (and any other unknown card of theirs outside the deck,
  such as a hand the Live log never listed). It is rolled or called like any chance:
  - **Before the first search**: the rest of the unseen cards are the deck, the
    `lookAtDeck` carries those `contents`, and the choice is among them. From then on the
    pool is known, so later searches are plain choices. `Chance::probability(outcome)` is
    the outcome's chance over the unseen cards (hypergeometric: the ways to pick each
    print's copies over C(unseen, count)); an outcome the unseen cards can't give is
    `NotPossible`. The solver plays from what the player knew: before their first search
    (`has_seen_deck`) that is no prize at all, even ones filled in later, so it runs on a
    record whose prizes are unknown there. Explore's `assume()`, which skipped this chance
    by assuming the prizes weren't the cards searched for, was removed with Explore
    (owner, 2026-11-30): before the first search the player didn't know their prizes, so
    assuming would overstate the odds.
  - **After the first search** (owner, 2026-11-29): once the player has seen their deck
    (`has_seen_deck`) but the record still doesn't know its pool (a Live import whose log
    didn't list the search's contents), the engine itself makes
    that assumption: no `Prizes` chance, the choice is among every unseen card that passes
    the filter, and the `lookAtDeck` has no `contents`. Before the first search the chance
    stays, since the solver needs it.
  With no unknown card outside the deck (prizes unknown once, all taken since) the unseen
  cards are the pool and there is no chance. A search of a deck whose decklist the session
  doesn't know (the opponent's, in a player-view record) stops with
  `EngineError::Unsupported`.
  The prizes are picked only from **Not seen yet** (M5 02's `own_deck`): a card known to be
  in the deck (shuffled back from the hand, the rest of a Ruler's Roar) can't be a prize, so
  an outcome that prizes it is `NotPossible` (owner, 2026-11-30; M6 ticket 01).
- **Draws from an unknown deck** (owner, grill 2026-11-30; M6 ticket 01). The solver plays
  turns from the turn player's view, where their deck's contents often aren't known. A draw
  from the player's own deck, when the session knows their decklist but not the deck's
  contents, is a `Cards` chance over **only the cards drawn**. The prizes are never rolled
  as a hidden step first: later decisions would depend on something the player couldn't
  see. The odds are from what the player knew at that node:
  - With no card of theirs seen going back into the deck since the setup, every unseen card
    is equally likely (4 unseen copies, 41 in deck and 6 prizes: 4/47).
  - Once one has, the prizes' weights below ("Exact after seen cards go back in", M6 30),
    so cards seen going back in come out likelier. (M6 01 used a lower bound here: Known
    in your deck 1/D each, the rest of Not seen yet sharing the other places evenly.)
  - After the first search with prizes the record never names (a Live import with the prize
    question skipped), the unnamed prizes count as **in the deck** (owner, 2026-11-30): the
    player knew them, so they never lower the odds of a line. The solver's deck is every
    unseen card (decklist − cards seen, D + k cards for k unnamed prizes), the k prizes are
    blanks that match nothing, a search can find any unseen card, and a draw takes each
    unseen copy at 1/(D + k). Deck-out still goes by the real deck count D: the k prizes
    count for odds only (owner, 2026-11-30). The results say so: "Includes 2 prizes the log doesn't name:
    the odds count them as in your deck." Before the first search nothing changes: the
    player really didn't know their prizes, so the search's `Prizes` chance stays.
  - **Exact after seen cards go back in** (owner, grill 2026-12-02; M6 ticket 30). The rule:
    the prizes were dealt at random from the deck after the opening hand and mulligans; a
    card of theirs the player saw after that isn't a prize; a card they saw go back into the
    deck is in it. A draw's odds are Bayes over where the prizes may be, given only what the
    player saw. The lower bound above (drawing a print that's also Known in your deck
    forgets which copy it was) is wrong both ways once a seen card is back in the deck: one
    seen Makuhita shuffled back by Lillie's Determination, one never seen (47 unseen, 6
    prizes), a Makuhita drawn: the other is prized 6/88 (6.8%) of the time, not 6/47. So the
    engine keeps the player's **prize splits** (how many of each print are prized), each
    with a weight, and each draw reweighs them by how likely the drawn prints were under
    each split and takes them out of the deck. A draw tells the engine the prints, never
    which copy, exactly what the player sees: it's one outcome, so no later decision can
    depend on the copy. The weights stay even (the uniform split above) until a seen card
    goes back in, and only prints seen going back in can become uneven, so there are few.
    A deck search still settles the prizes. Position keys include the weights. The
    knowledge lists (`own_deck`: Known in your deck, Not seen yet) stay as they are, the
    certain view the board shows; the weights only feed the chances. Built: the knowledge
    walk keeps the weights (`game::knowledge::PrizeWeights`, registry row "Prize weights") for
    each print seen going in; a chance's `UnknownDeck` carries them with the unknown prize
    count, its pool being the deck and the prizes together, and a draw's or a split's chance
    is a product over prints (a polynomial in the prizes). The first search's `Prizes` chance
    carries them too once any print is listed; with none it stays every set equally likely.
    A prize taken and seen before the first search reweighs its print by how many were
    prized. Checked against a brute-force deal of a small deck (`engine/exact_draws.rs`).
  - Out of scope until a card needs it: a card that moves cards into or out of the prizes
    unseen, the only face-down pile (Redeemable Ticket: the prizes to the bottom of the
    deck, the top cards as new prizes). Today's rules assume the prizes are one deal at
    setup; such a card needs its own handling (and turns the solver's ceiling off while it
    can be played) when its card file is written.
  - Known top and bottom cards come first and last as above; only the pool's part is the
    chance. The opponent's draws (no decklist) stay unknown instances with no pause.
  - A new game from a decklist alone can start in the player's view: the opening hand and
    mulligan redraws are this chance, and the prizes are dealt face down with no chance
    step until a search.
- `card!` expands to a `def()` with the card's name, display print, review status and
  effect; `solver/src/cards/mod.rs` lists every card file and looks them up by display
  print. A test checks each print is a display print in `cards.json` with that name.
- Card-file tests use `cards::testing`: a board against the passive opponent built from
  called outcomes (hand, Bench, prizes, the draw for turn), then the card is played and
  its choices and changes asserted.

- **Vanilla** cards (no text beyond cost and damage; 1,009 of the 2,827 attacks in
  `cards.json`), Basic Energy, and attack text that exactly matches an approved **template**
  get no hand-written file: their effect is worked out from the card's data as the engine
  is given it (M4 15, `solver/src/cards/generated.rs`), so no card data is built into the
  WASM. `cards::attack_script(card, position)` is the one rule for which attacks the engine
  can run: the card file's script for that attack (by name) wins, else none for an attack
  with no text, else the template's; only printed flat damage (or none) for now, otherwise
  `AttackUnsupported`. `cards::energy_provided(card)` is the type a Basic Energy provides
  (Special Energy provides nothing yet).
- Templates so far (each approved by the owner before it counts as verified): **Special
  Condition** (approved, owner, 2026-11-29), an attack whose whole text is "Your opponent's Active Pokémon is now Asleep."
  (or Burned, Confused, Paralyzed, Poisoned). It matches 77 attacks in `cards.json` (none
  Paralyzed); near misses such as "… is now Burned and Confused." or "… is now Poisoned.
  During Pokémon Checkup, …" don't match and stay unsupported until a card file covers them.
- The rest are written by Claude, with tests, as drafts.
- Card text comes from `cards.json`. Errata and rulings the owner gives become a test plus
  a comment in the card's file.
- Tests run under `cargo test`: set up a small board, play the card, assert the changes and
  choices.
- The M3.5 importer's per-card table (`solver/src/import/table.rs`) moves into the card
  files once the DSL exists.

### Order of work

By how much a card is played in the meta: a build step ranks card names from
`data/test-decklists.json` (refreshed daily) and ships **only the order**, never counts or
shares. The same order sorts card options in the UI (guess options, card pickers).

### Status: support and review

Two separate things, together `cards::status(card)` (M4 15): `Supported(Verified | Draft)`
or `Unsupported`. A card is supported when every part of it has an effect: a Pokémon's
Ability (from its card file) and each of its attacks (`cards::attack_script`), a Trainer's
card file, a Basic Energy's type. Its review is its card file's if it has one (a card file
wins over what would be generated), else verified. So Mr. Mime (TEF-63), with Eerie Wave in
its card file but not Look-Alike Show, is unsupported as a card while Eerie Wave works.
In `cards.json` today: 307 vanilla Pokémon, 27 Pokémon by the template, and the 8 Basic
Energy are supported and verified with no card file.
- **Support** (shown to users with analysis only): *supported*, or *unsupported* (treated as
  blank). Analysis results list "Unsupported cards" and mark them inside the line tree; the
  plain replay board shows none (owner, 2026-11-29/30): the site hands the board the support data only while the Analysis tab or sheet is open. A partly
  supported Pokémon is still unsupported.
- **Review** (shown to users, lightly): *verified* (vanilla, an approved template, or
  reviewed by the owner) or *draft* (live, with Claude's confidence, on the owner's review
  list). A draft card's close-up says "Not yet reviewed" on the test board (the replay viewer
  loads no support data); solver results note how many cards in the deck aren't reviewed yet. No
  warning on the board.

The owner reviews drafts in batches on a **test board**: the card's text, its effect, and
its tests running on a board: an internal page, not in the site's nav (Card coverage in
`ROADMAP.md`).

### Unsupported cards

| Kind | Behaviour |
|---|---|
| Item, Supporter | Can be played (counts as the Supporter for the turn); goes to the discard and does nothing. |
| Pokémon | Can be played, benched, evolved, retreated; takes damage and can be Knocked Out. Per part: an attack without an effect isn't offered (`AttackUnsupported`), nor an Ability without one (`AbilityUnsupported`); its supported attacks work. |
| Tool, Stadium | Can be attached or played (one Tool per Pokémon, one Stadium per turn); does nothing. |
| Special Energy | Can be attached (uses the attachment for the turn); provides nothing. |

A Pokémon with some parts supported (Mr. Mime TEF-63's Eerie Wave) is still unsupported as a
card, and the site names the parts without an effect. Built in M4 16; the tests are in
`solver/src/cards/unsupported.rs`.

**Blank cards in tests** (M6 26): a test that needs "a Trainer with no card file" uses the
test-only cards in `solver/src/cards/testing.rs` (`BLANK_ITEM`, `BLANK_ITEM_2`,
`BLANK_SUPPORTER`, set code `TEST-`), which `testing::cards()` adds to the card data. No real
card has their prints, so no card file can claim them, and writing a card file never breaks a
test about something else. Real cards stand in only where a test is about that card (and
`unsupported.rs`, which asserts each card it uses is unsupported). Real cards the solver tests
still rely on as blank (Kadabra, Mega Lucario ex…) are listed in `testing::USED_AS_BLANK`; a
fast test fails, naming the card, once one gets a card file. `testing::real_cards()` is the
data without them (the card support data).

The goal is every card supported; unsupported is the fallback, not a plan.

## Cheats and the passive opponent

- **Cheats** (M9, after the solver): a toolbox to change the table outside the rules: add or remove damage
  counters, put a card in a hand, move or remove cards, name an unknown card (the
  opponent's hand card is "Boss's Orders"). Each use is an action of its own (`cheat`) with
  free changes. Analysis after a cheat still runs, with an asterisk: "position includes
  cheats".
- **Passive opponent**: when a solver run starts from a decklist alone, the
  opponent has a 60-card deck: 59 unknown cards (7 in hand, 6 prized, 46 in the deck) and a
  **placeholder Pokémon** in the Active Spot, and takes every turn as draw then end turn. The
  placeholder is a made-up Basic with no attacks, Ability or Weakness, shown as "Opponent's
  Pokémon" (the one card not from `cards.json`). Cheats can replace it or add Benched Pokémon (so Boss's Orders has a
  target). From a real record, the opponent is whatever the record holds; analysis past the
  end of your turn plays their turns as draw then end turn, keeping their real board
  (`docs/solver.md`).

## Format additions

Added with the code that first writes them:
- `called` on a node whose chance outcome was named (M4 02, the setup).
- The placeholder Pokémon's print, `"placeholder"`, and the passive opponent's 60-card start
  deck it comes out of (M4 02; `docs/game-format.md`, "State").
- `cheat` action with free changes (planned, M9, with the cheats toolbox).
