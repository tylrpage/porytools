// The page's goals and their runs (docs/replay-viewer.md, Running): kept until the page is
// left (goals join the Study in ticket 07); runs survive moving between nodes.
import { useCallback, useRef, useState } from 'react'
import type { Card } from '../cards/types.ts'
import type { AnalysisRunner, OddsJob } from '../game/analysis.ts'
import type { GoalOdds } from '../game/types/GoalOdds'
import type { NoteAt } from './study.ts'

export type RunStatus =
  | { kind: 'waiting' }
  | { kind: 'running'; since: number }
  | { kind: 'done'; odds: GoalOdds }
  | { kind: 'cancelled' }
  | { kind: 'failed'; message: string }

/** A goal set at a node and its run. Kept until the page is left (goals join the Study in
 *  ticket 07). */
export interface GoalRun {
  id: number
  /** The node it was set at (the one shown, even when it analyses from the one before). */
  at: NoteAt
  words: string
  job: OddsJob
  /** The turn player's cards, for the result's support lines. */
  cards: Card[]
  /** Prizes the record doesn't name, counted in the deck. */
  unnamedPrizes: number
  status: RunStatus
}

export type NewGoal = Omit<GoalRun, 'id' | 'status'>

/** The page's goals and their runs: runs survive moving between nodes; Cancel stops one. */
export function useGoalRuns(runner: AnalysisRunner) {
  const [runs, setRuns] = useState<GoalRun[]>([])
  const cancels = useRef(new Map<number, () => void>())
  const next = useRef(0)

  const start = useCallback(
    (run: GoalRun) => {
      const set = (status: RunStatus) =>
        setRuns((rs) => rs.map((r) => (r.id === run.id ? { ...r, status } : r)))
      const done = (status: RunStatus) => {
        cancels.current.delete(run.id)
        set(status)
      }
      cancels.current.set(
        run.id,
        runner.run(run.job, {
          onStart: () => set({ kind: 'running', since: Date.now() }),
          onDone: (odds) => done({ kind: 'done', odds }),
          onError: (message) => done({ kind: 'failed', message }),
        }),
      )
    },
    [runner],
  )

  const add = (goal: NewGoal) => {
    const run: GoalRun = { ...goal, id: next.current++, status: { kind: 'waiting' } }
    setRuns((rs) => [...rs, run])
    start(run)
  }
  const cancel = (id: number) => {
    cancels.current.get(id)?.()
    cancels.current.delete(id)
    setRuns((rs) => rs.map((r) => (r.id === id ? { ...r, status: { kind: 'cancelled' } } : r)))
  }
  const rerun = (run: GoalRun) => {
    const again: GoalRun = { ...run, status: { kind: 'waiting' } }
    setRuns((rs) => rs.map((r) => (r.id === run.id ? again : r)))
    start(again)
  }
  return { runs, add, cancel, rerun }
}
