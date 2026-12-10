// Where a goal of the Analysis tab runs from, and the run's job (docs/replay-viewer.md, The
// Analysis tab). Shared by the Replay page and the report repro script
// (`web/scripts/repro/repro.ts`), so a report reruns exactly the job the page sent.
import type { CardDb } from '../cards/db.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { turnPlayer } from '../game/replay.ts'
import type { GameRecord, Solver, State } from '../game/solver.ts'
import { goalOf, playerEntries, resolveStored } from './goals.ts'
import { isAvailable, thinningOf, type GoalGoing, type NoteAt, type StudyGoal } from './study.ts'
import type { RunSpec } from './useGoalRuns.ts'

/** Where analysis runs from at the node shown. */
export interface AnalysisFrom {
  /** The node the run starts from (undefined: the start). At "Ended your turn", the node
   *  just before the turn ended. */
  node: number | undefined
  /** The state there. */
  state: State | undefined
  /** The player whose goals run there (null: none do). */
  analyst: number | null
  /** At node 0 or an import's setup nodes: going first or second as the record says (null:
   *  it doesn't); null in a turn. */
  setup: { going: GoalGoing | null } | null
}

/** Where analysis runs from with `nodeShown` shown: `line` is the main line's nodes and
 *  `states` the state before any of them, then after each; `firstPlayer` who went first at
 *  the end of the line on the board. Always the turn player's knowledge; at node 0 or an
 *  import's setup nodes, the record's player (Player 1 on an all-seeing record). */
export function analysisFrom(
  record: GameRecord,
  line: number[],
  states: readonly State[],
  nodeShown: NoteAt,
  firstPlayer: number | null = states.at(-1)?.firstPlayer ?? null,
): AnalysisFrom {
  const at = nodeShown === null ? 0 : line.indexOf(nodeShown) + 1
  const endedTurn = nodeShown !== null && record.nodes[nodeShown].action.type === 'endTurn'
  const from = endedTurn ? at - 1 : at
  const state = states[from] as State | undefined
  const mover =
    state?.phase === 'play' && state.firstPlayer !== null
      ? turnPlayer(state.turn, state.firstPlayer)
      : null
  const yourTurn = mover !== null && (record.viewpoint === 'all' || record.viewpoint === mover)
  const inSetup = state?.phase === 'setup'
  const you = record.viewpoint === 'all' ? 0 : record.viewpoint
  return {
    node: from > 0 ? line[from - 1] : undefined,
    state,
    analyst: yourTurn ? mover : inSetup ? you : null,
    setup: inSetup
      ? { going: firstPlayer === null ? null : firstPlayer === you ? 'first' : 'second' }
      : null,
  }
}

/** The cards the analyst's goals can name there (`AnalysisFrom`'s state and analyst). */
export function analysisEntries(
  db: CardDb,
  record: GameRecord,
  state: State | undefined,
  analyst: number | null,
): DeckEntry[] {
  return state && analyst !== null ? playerEntries(db, record, state, analyst) : []
}

/** A goal's run from there: its job and what its result shows; null when it can't run.
 *  `cards` is `analysisCards(db, record)`. */
export function goalRunSpec(
  db: CardDb,
  solver: Solver,
  record: GameRecord,
  from: AnalysisFrom,
  entries: DeckEntry[],
  goal: StudyGoal,
  cards: string,
): RunSpec | null {
  const { analyst, node } = from
  if (analyst === null || !isAvailable(goal)) return null
  let unnamedPrizes = 0
  try {
    const known = solver.knowledge(record, node, analyst as 0 | 1)
    unnamedPrizes = known.players[analyst].ownDeck?.unnamedPrizes ?? 0
  } catch {
    // No line about unnamed prizes.
  }
  const parts = resolveStored(entries, goal.rows, goal.groups)
  return {
    job: {
      record: JSON.stringify(record),
      node,
      goal: JSON.stringify(goalOf(db, parts)),
      horizon: goal.horizon,
      cards,
      ...(goal.going ? { going: goal.going } : {}),
      thinning: thinningOf(goal),
    },
    cards: entries.map((e) => e.card),
    unnamedPrizes,
    parts,
  }
}
