# Game engine

The rules of the Pokémon TCG as code: which commands are legal in a state, and what they
do. One engine serves Explore (playing on from any point of a record in the replay viewer),
the solver, and later the importer's card knowledge. Designed with the owner on 2026-11-25/26
(`/grill-with-docs`); terms are in `GLOSSARY.md`. The record format it writes is
`docs/game-format.md`; the solver on top of it is `docs/solver.md`.

## Decisions

| Topic | Decision |
|---|---|
| Scope | The **full two-player rules** from the start, built in layers: (1) setup and mulligans, (2) your turn (play, attach, evolve, retreat, once-per-turn, evolution timing, attack costs), (3) attacks, damage, Weakness/Resistance, KOs, prizes, (4) Checkup, Special Conditions, win and lose. The solver needs only 1–2 plus attack costs. |
| Rules authority | The official rulebook and rulings. Where PTCG Live behaves differently, the engine follows the official rules and the difference goes in `docs/live-differences.md` (the importer still reads Live's behaviour). The owner rules on anything unclear. |
| One mutation path | The engine never changes state itself. It turns a command into record **actions with changes**, and the fold (`solver/src/game/fold.rs`) applies them. Engine output is therefore always a valid, viewable record. |
| One implementation | Explore and the solver run the same engine over the fold's state + history. No second, compact rules implementation. Solver-specific caches (per-turn summaries, transposition keys) live in the solver, not in the engine; the engine's queries stay plain. |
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
  outcomes, so it can be resolved **randomly** or **called** (the driver names the outcome)
  with one mechanism. New cards add outcomes, not new mechanisms.

Whoever drives the engine answers choices and chance: the player in Explore, the solver's
policy or search, a test, or (later) the importer. A called outcome is stored as an ordinary
change on a node marked `called`; its probability is a query over what the player knew,
never stored. Only outcomes that are still possible can be called.

## The loop

After Pichu's resolver (the owner's earlier C# engine, `tylrpage/ptcg-pichu`):

1. **Legal commands: generate, then check.** Candidate commands are built from the state
   and filtered through the same check that runs on submit. Every rejected candidate has a
   **reason** (`SupporterAlreadyPlayed`, `BenchFull`, `FirstTurnGoingFirst`, …), which
   Explore shows when a player taps a card whose action isn't offered.
2. **Step queue.** A command queues steps; a step produces changes (applied by the fold)
   and may queue more steps at the front, so complex effects build on simple ones. Steps
   are **plain data**, so an in-progress effect can be cloned (the solver branches at a
   choice) and held between clicks (Explore). Card effects compile to steps, not closures.
3. **Pause** at a choice or chance step until the driver answers.
4. **Check ladder** when the queue is empty: Knock Outs → prizes owed → win/lose →
   promote a new Active, rerun until nothing fires (the rulebook's checks between actions).
5. The **engine session** (fold state + step queue + pending choice) is not part of the
   record. A record gets an action only once it is complete: a half-played Ultra Ball lives
   only in the session.

Randomness is seeded and deterministic (as Pichu's `TinyRNG`), for reproducible tests and
solver samples.

## Effect kinds

1. **One-shot**: Trainers, attack effects, on-play effects. A script of steps that pauses at
   choices and chance.
2. **Activated**: Abilities ("once during your turn"). A legal command while its condition
   query holds.
3. **Triggered**: "when you play this Pokémon from your hand onto your Bench", "when this
   Pokémon is Knocked Out", between turns. Fire on matching changes; when one player
   controls several at once, they choose the order (a choice).
4. **Continuous**: Tool +HP, Stadium rules, cost changes, "can't be affected by…". Never
   stored; worked out as queries over the table each time they matter.
5. **Replacement / prevention**: "prevent all damage…", "instead of…". Hooks at fixed steps of
   the damage pipeline (base damage → attacker's effects → Weakness → Resistance →
   defender's effects) and of a few other events (Knock Out, discard).

This outline comes from the rulebook. It is cross-checked at the start of M4 against how
PTCG Live plays (trigger timing, simultaneous triggers, order of continuous and
replacement effects) and the owner's Pichu sessions; notes go into this file in our own
words.

## Card files

One Rust file per card under `solver/src/cards/<set>/`, keyed by the card's display print,
with the effect in a declarative DSL, any one-off hook, and its tests:

```rust
// Nest Ball (SVI-181)
card! {
    review: Verified,
    item: search(Deck, basic_pokemon(), up_to(1), Bench).then(shuffle_deck()),
}
#[test] fn benches_a_basic() { … }
```

- **Vanilla** cards (no text beyond cost and damage; 1,009 of the 2,827 attacks in
  `cards.json`) and text that exactly matches an approved **template** get no hand-written
  file: a generator writes them from `cards.json`.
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

Two separate things:
- **Support** (shown to users): *supported*, or *unsupported* (treated as blank, marked on
  the board, in the log and in results).
- **Review** (shown to users, lightly): *verified* (vanilla, an approved template, or
  reviewed by the owner) or *draft* (live, with Claude's confidence, on the owner's review
  list). A draft card's close-up says "Not yet reviewed"; solver results note how many
  cards in the deck aren't reviewed yet. No warning on the board.

The owner reviews drafts in batches on a **test board**: the card's text, its effect, and
its tests running on a board (part of Explore, M5).

### Unsupported cards

| Kind | Behaviour |
|---|---|
| Item, Supporter | Can be played (counts as the Supporter for the turn); goes to the discard and does nothing. |
| Pokémon | Can be played, benched, evolved, retreated; takes damage and can be Knocked Out. Can't attack or use its Ability. |
| Tool, Stadium | Can be attached or played; does nothing. |
| Special Energy | Can be attached (uses the attachment for the turn); provides nothing. |

The goal is every card supported; unsupported is the fallback, not a plan.

## Explore extras

- **Cheats**: a toolbox to change the table outside the rules: add or remove damage
  counters, put a card in a hand, move or remove cards, name an unknown card (the
  opponent's hand card is "Boss's Orders"). Each use is an action of its own (`cheat`) with
  free changes. Analysis after a cheat still runs, with an asterisk: "position includes
  cheats".
- **Passive opponent**: when a solver run (or Explore) starts from a decklist alone, the
  opponent has 60 unknown cards (7 in hand, 6 prized), takes every turn as draw then end
  turn, and has a **placeholder Pokémon** in the Active Spot: a made-up Basic with no
  attacks, Ability or Weakness, shown as "Opponent's Pokémon" (the one card not from
  `cards.json`). Cheats can replace it or add Benched Pokémon (so Boss's Orders has a
  target). From a real record, the opponent is whatever the record holds.

## Format additions (planned, M4–M5)

Not in the Rust types yet; added with the code that first writes them:
- `called` mark on a node whose chance outcome was named.
- `cheat` action with free changes.
- The placeholder Pokémon's print ID.
