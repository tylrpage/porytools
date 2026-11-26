// Samples for the replay page. They are the Rust tests' fixtures, so `cargo test` keeps them
// valid: two hand-written records, and a real PTCG Live log with the decklist it imports with.
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import solverOpening from '../../../solver/tests/fixtures/solver-opening.json?raw'
import liveLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import liveDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'

export const SAMPLES: { name: string; json: string }[] = [
  { name: 'Sample: a PTCG Live game', json: liveGame },
  { name: 'Sample: solver turn 1, with a branch', json: solverOpening },
]

export const LIVE_SAMPLE = { log: liveLog, deck: liveDeck }
