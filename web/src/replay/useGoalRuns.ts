// The page's goal runs (docs/replay-viewer.md, Running): a goal is in the Study, its run is
// not. Runs start when the goal's node is reached, survive moving between nodes, and are
// gone when the page is left; results are never saved.
import { useCallback, useRef, useState } from 'react'
import type { Card } from '../cards/types.ts'
import type { AnalysisRunner, OddsJob } from '../game/analysis.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer'
import type { SolverReport } from '../game/types/SolverReport'
import type { ResolvedPart } from './goals.ts'

export type RunStatus =
  | { kind: 'waiting' }
  /** Since when, and the share finished as last reported (at `at`), for the time left. */
  | { kind: 'running'; since: number; share?: { share: number; at: number } }
  | { kind: 'done'; answer: GoalAnswer }
  /** The search passed its position cap: the solver section names the widest draw. */
  | { kind: 'tooBig'; solver?: SolverReport }
  /** The line rules don't answer this goal yet. */
  | { kind: 'notAnsweredYet' }
  | { kind: 'cancelled' }
  /** The run failed: why, and the solver section where it was raised (for Copy error). */
  | { kind: 'failed'; message: string; solver?: SolverReport }

/** What a run needs, worked out at the goal's node. */
export interface RunSpec {
  job: OddsJob
  /** The turn player's cards, for the result's support lines. */
  cards: Card[]
  /** Prizes the record doesn't name, counted in the deck. */
  unnamedPrizes: number
  /** The goal's rows as the job's goal was made from them, for the 0% line's words. */
  parts: ResolvedPart[][]
}

export interface GoalRun extends RunSpec {
  status: RunStatus
}

/** The page's runs, by goal id: runs survive moving between nodes; Cancel stops one. */
export function useGoalRuns(runner: AnalysisRunner) {
  const [runs, setRuns] = useState<ReadonlyMap<number, GoalRun>>(new Map())
  const cancels = useRef(new Map<number, () => void>())
  // Goals started this visit, known at once (before the state catches up).
  const started = useRef(new Set<number>())

  const patch = (id: number, change: (r: GoalRun) => GoalRun) =>
    setRuns((rs) => {
      const run = rs.get(id)
      return run ? new Map(rs).set(id, change(run)) : rs
    })

  const launch = useCallback(
    (id: number, spec: RunSpec) => {
      const set = (status: RunStatus) => patch(id, (r) => ({ ...r, status }))
      const done = (status: RunStatus) => {
        cancels.current.delete(id)
        set(status)
      }
      cancels.current.set(
        id,
        runner.run(spec.job, {
          onStart: () => set({ kind: 'running', since: Date.now() }),
          onShare: (share) =>
            patch(id, (r) =>
              r.status.kind === 'running'
                ? { ...r, status: { ...r.status, share: { share, at: Date.now() } } }
                : r,
            ),
          onDone: (answer) => done({ kind: 'done', answer }),
          onTooBig: (solver) => done({ kind: 'tooBig', solver }),
          onNotAnsweredYet: () => done({ kind: 'notAnsweredYet' }),
          onError: (message, solver) => done({ kind: 'failed', message, solver }),
        }),
      )
    },
    [runner],
  )

  /** Whether the goal has been run (or is running) since the page opened. */
  const has = (id: number) => started.current.has(id)

  const start = (id: number, spec: RunSpec) => {
    started.current.add(id)
    setRuns((rs) => new Map(rs).set(id, { ...spec, status: { kind: 'waiting' } }))
    launch(id, spec)
  }
  const cancel = (id: number) => {
    cancels.current.get(id)?.()
    cancels.current.delete(id)
    patch(id, (r) => ({ ...r, status: { kind: 'cancelled' } }))
  }
  const rerun = (id: number) => {
    const run = runs.get(id)
    if (!run) return
    patch(id, (r) => ({ ...r, status: { kind: 'waiting' } }))
    launch(id, run)
  }
  /** The goal changed or is gone: stop its run and drop it, so a changed goal starts afresh. */
  const forget = (id: number) => {
    cancels.current.get(id)?.()
    cancels.current.delete(id)
    started.current.delete(id)
    setRuns((rs) => {
      const next = new Map(rs)
      next.delete(id)
      return next
    })
  }
  return { runs, has, start, cancel, rerun, forget }
}
