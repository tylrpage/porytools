// For page tests: a stand-in for the analysis Worker (analysisWorker.ts). Install it with
// `vi.stubGlobal('Worker', FakeWorker)`; it keeps the runs it's sent and the test answers them.
import { act } from '@testing-library/react'
import type { AnalysisMessage, AnalysisReply } from './analysis.ts'
import type { GoalAnswer } from './types/GoalAnswer'
import type { GoalOdds } from './types/GoalOdds'

export class FakeWorker {
  static all: FakeWorker[] = []
  posted: AnalysisMessage[] = []
  answered = 0
  terminated = false
  onmessage: ((e: { data: AnalysisReply }) => void) | null = null
  onerror: ((e: { message?: string }) => void) | null = null
  constructor() {
    FakeWorker.all.push(this)
  }
  postMessage(m: AnalysisMessage) {
    this.posted.push(m)
  }
  terminate() {
    this.terminated = true
  }
}

/** The runs sent and not yet answered, on live workers, oldest first. */
export const running = () =>
  FakeWorker.all.flatMap((w) =>
    w.terminated ? [] : w.posted.slice(w.answered).map((job) => ({ worker: w, job })),
  )

/** Answers the oldest run still going (one search, within its cap): with a line tree, or just
 *  the number (no tree shows). */
export function answer(odds: GoalOdds | GoalAnswer) {
  const [run] = running()
  if (!run) throw new Error('No run is going')
  run.worker.answered++
  const json = JSON.stringify({ kind: 'answer', answer: odds, positions: 1 })
  act(() => run.worker.onmessage!({ data: { id: run.job.id, json } }))
}

/** Answers the oldest run still going as past its position cap ("Too big for now"). */
export function tooBig() {
  const [run] = running()
  if (!run) throw new Error('No run is going')
  run.worker.answered++
  const json = JSON.stringify({ kind: 'tooBig' })
  act(() => run.worker.onmessage!({ data: { id: run.job.id, json } }))
}

/** Answers the oldest run still going as before the player's first deck search. */
export function beforeFirstSearch() {
  const [run] = running()
  if (!run) throw new Error('No run is going')
  run.worker.answered++
  const json = JSON.stringify({ kind: 'beforeFirstSearch' })
  act(() => run.worker.onmessage!({ data: { id: run.job.id, json } }))
}

/** Fails the oldest run still going, as the solver does when it throws. */
export function fail(message: string) {
  const [run] = running()
  if (!run) throw new Error('No run is going')
  run.worker.answered++
  act(() => run.worker.onmessage!({ data: { id: run.job.id, error: message } }))
}
