// Samples for the replay page. They are the Rust tests' fixtures, so `cargo test` keeps them
// valid: two hand-written records, and real PTCG Live logs with the decklists they import with.
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import solverOpening from '../../../solver/tests/fixtures/solver-opening.json?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'

export const SAMPLES: { name: string; json: string }[] = [
  { name: 'A PTCG Live game', json: liveGame },
  { name: 'Solver turn 1, with a branch', json: solverOpening },
]

export const LIVE_SAMPLES: { name: string; log: string; deck: string }[] = [
  { name: 'Festival Lead vs N’s Zoroark', log: fleadLog, deck: fleadDeck },
  { name: 'Mega Lucario vs Ceruledge (with board questions)', log: lucarioLog, deck: lucarioDeck },
]
