// Runs the solver's line tree off the main thread (docs/replay-viewer.md, Running): a search
// can take seconds, so each goal runs in a Web Worker (analysisWorker.ts) with its own copy of
// the WASM solver: one worker call a goal, within a position cap (docs/solver.md, "Running
// it"). Runs queue and start in the order asked; Cancel stops the worker (a WASM call can't be
// interrupted) and the next run gets a fresh one.
import type { CardDb } from '../cards/db.ts'
import { cardDataFor, type GameRecord } from './solver.ts'
import type { Attempt } from './types/Attempt'
import type { GoalAnswer } from './types/GoalAnswer'
import type { Going } from './types/Going'
import type { Horizon } from './types/Horizon'
import type { SolverReport } from './types/SolverReport'
import type { Thinning } from './types/Thinning'
import * as wasm from './wasm/porytools_solver.js'

/** One run's arguments, as the WASM `line_tree` takes them. */
export interface OddsJob {
  /** The record, as JSON. */
  record: string
  /** The node to analyse from (undefined: the start). */
  node: number | undefined
  /** A `Goal`, as JSON. */
  goal: string
  /** When the goal must hold by. */
  horizon: Horizon
  /** The card data the run needs, as JSON (`analysisCards`). */
  cards: string
  /** Going first or second, for a setup horizon on a record that doesn't say. */
  going?: Going
  /** How much thinning the line rules try (none: all of it). */
  thinning?: Thinning
}

/** A message sent to a worker: a run's job, the most positions it may search (none: no cap)
 *  and the most WASM memory it may hold, in bytes (none: no limit). */
export type AnalysisMessage = OddsJob & { id: number; max?: number; maxMemory?: number }
/** A worker's answer, an `Attempt` as JSON, or why it failed. */
/** A run's answer (`json`, an `Attempt`) or error, or, while it goes, the share of it finished
 *  (0 to 1, never falling; docs/solver.md, "Running it"). */
export type AnalysisReply =
  { id: number; json: string } | { id: number; error: string } | { id: number; share: number }

/** What the runner needs of a worker (a Web Worker, or a stand-in). */
export interface WorkerLike {
  postMessage(message: AnalysisMessage): void
  onmessage: ((e: { data: AnalysisReply }) => void) | null
  onerror: ((e: { message?: string }) => void) | null
  terminate(): void
}

/** A worker's answer to a message, with the WASM loaded: JSON, or it throws. `onShare` is
 *  called with the share of the run finished as it goes. A run that ran the WASM out of memory
 *  answers Too big. */
export function answerMessage(m: AnalysisMessage, onShare?: (share: number) => void): string {
  return tooBigIfOutOfMemory(
    () =>
      wasm.line_tree(
        m.record,
        m.node,
        m.goal,
        m.horizon,
        m.cards,
        m.going,
        m.thinning,
        m.max,
        m.maxMemory,
        onShare,
      ),
    () => wasm.ran_out_of_memory(),
  )
}

/** `run`'s answer, or, when it throws because an allocation failed (`ranOut`), a Too big
 *  answer: running out of memory reads "Too big for now", never a crash (docs/solver.md,
 *  "Running it"). Any other error is thrown on. */
export function tooBigIfOutOfMemory(run: () => string, ranOut: () => boolean): string {
  try {
    return run()
  } catch (e) {
    if (!ranOut()) throw e
    const tooBig: Attempt = {
      kind: 'tooBig',
      solver: { draws: [], harmless: [], tooBig: { draws: 0, positions: 0, memory: true } },
    }
    return JSON.stringify(tooBig)
  }
}

export interface RunEvents {
  /** The run's workers took it. */
  onStart(): void
  /** The share of the run finished so far (0 to 1, never falling), for the time left. */
  onShare?(share: number): void
  onDone(answer: GoalAnswer): void
  /** The search passed the position cap or the memory cap ("Too big for now"), or ran the
   *  WASM out of memory: the solver section names the widest draw the line rules built. */
  onTooBig(solver?: SolverReport): void
  /** The line rules don't answer this goal yet ("Not available yet"). */
  onNotAnsweredYet(): void
  /** The run failed: its message, and the solver section where the line rules raised it (none
   *  when the worker itself failed). */
  onError(message: string, solver?: SolverReport): void
}

export interface AnalysisRunner {
  /** Queues a run. Returns its Cancel: a waiting run leaves the queue, a running one's workers
   *  stop. A cancelled run sends no more events. */
  run(job: OddsJob, events: RunEvents): () => void
  /** Stops every run and worker (leaving the page). */
  dispose(): void
}

/** The position cap of one search (docs/solver.md, "Running it"): a safety limit, sized by
 *  memory, not time (M6b 47). With the estimated time left and Cancel the player decides how
 *  long to wait; the cap only keeps a run from taking the tab down. A run's WASM memory grows
 *  with its positions: 200 to 700 bytes a position on the long runs measured, 1,400 on one
 *  with a wide stored tree. At 2,000,000 that is about 0.4 to 1.4 GB, 2.8 GB at worst, under
 *  the 4 GiB a WASM module can hold. Counted in positions, not seconds, so a goal gets the same
 *  answer on every machine. */
export const POSITION_CAP = 2_000_000

/** The WASM memory one run may hold, in bytes (docs/solver.md, "Running it"): past it the
 *  run answers Too big, well before the browser runs out (half of WASM's 4 GiB). It stops a
 *  run whose positions cost more memory than measured; the position cap stops the rest
 *  first. */
export const MEMORY_CAP = 2 ** 31

interface Pending {
  job: OddsJob
  events: RunEvents
}

/** A runner over workers made by `spawn`: one run at a time, in one worker, searching at most
 *  `cap` positions and holding at most `memory` bytes. */
export function createAnalysisRunner(
  spawn: () => WorkerLike,
  cap = POSITION_CAP,
  memory = MEMORY_CAP,
): AnalysisRunner {
  let queue: Pending[] = []
  let current: { run: Pending; worker: WorkerLike; id: number } | undefined
  let nextId = 0

  /** Ends the current run: its worker stops, and the next run starts. */
  const end = (then: () => void) => {
    current?.worker.terminate()
    current = undefined
    then()
    pump()
  }

  function pump() {
    if (current) return
    const run = queue.shift()
    if (!run) return
    const worker = spawn()
    const id = nextId++
    current = { run, worker, id }
    worker.onmessage = ({ data }) => {
      if (current?.worker !== worker || data.id !== id) return
      if ('share' in data) return run.events.onShare?.(data.share)
      if ('error' in data) return end(() => run.events.onError(data.error))
      const attempt = JSON.parse(data.json) as Attempt
      if (attempt.kind === 'answer') end(() => run.events.onDone(attempt.answer))
      else if (attempt.kind === 'failed')
        end(() => run.events.onError(attempt.message, attempt.solver))
      else if (attempt.kind === 'notAnsweredYet') end(() => run.events.onNotAnsweredYet())
      else end(() => run.events.onTooBig(attempt.solver))
    }
    worker.onerror = (e) => {
      if (current?.worker !== worker) return
      end(() => run.events.onError(e.message || 'The run failed'))
    }
    run.events.onStart()
    worker.postMessage({ ...run.job, id, max: cap, maxMemory: memory })
  }

  return {
    run(job, events) {
      const run = { job, events }
      queue.push(run)
      pump()
      return () => {
        queue = queue.filter((r) => r !== run)
        if (current?.run === run) end(() => {})
      }
    },
    dispose() {
      queue = []
      current?.worker.terminate()
      current = undefined
    },
  }
}

/** A worker on the main thread, for where there's no Worker (tests under jsdom). The page has
 *  already loaded the WASM module. */
function inThread(): WorkerLike {
  let stopped = false
  const worker: WorkerLike = {
    onmessage: null,
    onerror: null,
    postMessage(m) {
      setTimeout(() => {
        if (stopped) return
        let reply: AnalysisReply
        try {
          reply = { id: m.id, json: answerMessage(m) }
        } catch (e) {
          reply = { id: m.id, error: (e as Error).message ?? String(e) }
        }
        if (!stopped) worker.onmessage?.({ data: reply })
      })
    },
    terminate() {
      stopped = true
    },
  }
  return worker
}

/** The page's runner: a Web Worker a run in the browser, the main thread where there are
 *  none. */
export function analysisRunner(): AnalysisRunner {
  return createAnalysisRunner(() =>
    typeof Worker === 'undefined'
      ? inThread()
      : (new Worker(new URL('./analysisWorker.ts', import.meta.url), {
          type: 'module',
        }) as unknown as WorkerLike),
  )
}

/** The card data a run on `record` needs: every card the record names (decklists and the
 *  cards dealt), and what they evolve from. As JSON, for `OddsJob.cards`. */
export function analysisCards(db: CardDb, record: GameRecord): string {
  const prints = new Set<string>()
  JSON.stringify(record, (_, value: unknown) => {
    if (typeof value === 'string' && db.cardOfPrint(value)) prints.add(value)
    return value
  })
  return JSON.stringify(
    cardDataFor(
      db,
      [...prints].map((p) => [p, 1] as const),
      '',
    ),
  )
}
