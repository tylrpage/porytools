// Samples for the replay page. They are the Rust tests' fixtures, so `cargo test` keeps them
// valid: two hand-written records, the engine against the passive opponent from the setup through
// an evolution and a retreat to a first attack, the engine with two known decks trading Special
// Conditions through Pokémon Checkup, an attack that Knocks Out the opponent's Active (all three
// written by `cargo test`), and real PTCG Live logs with the decklists they import with.
import engineConditions from '../../../solver/tests/fixtures/engine-conditions.json?raw'
import engineKnockOut from '../../../solver/tests/fixtures/engine-knock-out.json?raw'
import engineSample from '../../../solver/tests/fixtures/engine-sample.json?raw'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import solverOpening from '../../../solver/tests/fixtures/solver-opening.json?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import alakazamLog from '../../../solver/tests/fixtures/live/alakazam-dragapult.txt?raw'
import alakazamDeck from '../../../solver/tests/fixtures/live/alakazam-dragapult.deck.txt?raw'
import boardYouLog from '../../../solver/tests/fixtures/live/q-board-you.txt?raw'
import boardYouDeck from '../../../solver/tests/fixtures/live/q-board-you.deck.txt?raw'
import boardOppLog from '../../../solver/tests/fixtures/live/q-board-opponent.txt?raw'
import boardOppDeck from '../../../solver/tests/fixtures/live/q-board-opponent.deck.txt?raw'
import dialogsLog from '../../../solver/tests/fixtures/live/q-dialogs.txt?raw'
import dialogsDeck from '../../../solver/tests/fixtures/live/q-dialogs.deck.txt?raw'

export const SAMPLES: { name: string; json: string }[] = [
  { name: 'A PTCG Live game', json: liveGame },
  { name: 'Solver turn 1, with a branch', json: solverOpening },
  { name: 'Passive opponent: evolve, retreat, attack', json: engineSample },
  { name: 'Special Conditions and Pokémon Checkup', json: engineConditions },
  { name: 'A Knock Out: Mega Brave, prizes, promote', json: engineKnockOut },
]

export const LIVE_SAMPLES: { name: string; log: string; deck: string }[] = [
  { name: 'Festival Lead vs N’s Zoroark', log: fleadLog, deck: fleadDeck },
  { name: 'Mega Lucario vs Ceruledge (with board questions)', log: lucarioLog, deck: lucarioDeck },
  { name: 'Alakazam vs Dragapult (mulligans, Rare Candy)', log: alakazamLog, deck: alakazamDeck },
  // Hand-written question logs (docs/live-import.md, Tests), only under `npm run dev`.
  ...(import.meta.env.DEV
    ? [
        { name: 'Test: your board picks', log: boardYouLog, deck: boardYouDeck },
        { name: 'Test: opponent board picks', log: boardOppLog, deck: boardOppDeck },
        { name: 'Test: dialogs (prints, hand, prizes)', log: dialogsLog, deck: dialogsDeck },
      ]
    : []),
]
