# Card effects as a Rust DSL

The plan was a small effect DSL in data files (YAML) with per-card tests. A full rules
engine (`docs/engine.md`) meets many one-off effects (odd Ability timing, replacement and
continuous effects), so each card is instead one Rust file under `solver/src/cards/<set>/`:
its effect in a declarative DSL that reads close to data, any one-off hook, and its tests,
together. The DSL compiles to plain-data engine steps, so in-progress effects can still be
cloned and paused.

**Why:** wrong shapes and typos fail at compile time instead of in a loader; data, hook and
tests sit in one file instead of three; renaming a primitive updates every card; no schema
or loader layer. The owner reviews behaviour on the test board rather than in the file, so
YAML's extra readability buys little.

**Considered options:** pure data DSL (every oddity becomes a primitive); YAML data plus
named Rust hooks (one card split over several files and languages); unstructured Rust per
card, as PTCG Live does (flexible, but no shared vocabulary for templates and review).

**Consequences:** card changes need a WASM rebuild; vanilla and template-matched cards are
generated from `cards.json` rather than hand-written; the old `effects/` folder goes.
