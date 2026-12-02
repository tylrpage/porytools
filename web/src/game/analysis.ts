// Runs the solver's odds and line tree off the main thread (docs/replay-viewer.md, Running): a
// search can take seconds or minutes, so it goes to Web Workers (analysisWorker.ts), each with
// its own copy of the WASM solver. One run at a time uses the whole pool, one worker per core
// (docs/solver.md, "Many workers"): one exact search with a small cap first (most goals end
// there), then a worker splits the search into subproblems, the workers take them from a queue
// (sizes vary a lot), and a worker combines their answers into the answer one search gives,
// dropping the ones it no longer needs. Past the budget's cap the goal is estimated instead
// (docs/solver.md, "Estimates"), each estimate cheaper than the last, the last with no cap.
// With one worker, each try is one call. Runs queue and start in the order asked; Cancel stops
// every worker of a run (a WASM call can't be interrupted) and the next run gets fresh ones.
import type { CardDb } from '../cards/db.ts'
import { cardDataFor, type GameRecord } from './solver.ts'
import type { Attempt } from './types/Attempt'
import type { GoalAnswer } from './types/GoalAnswer'
import type { Going } from './types/Going'
import type { Horizon } from './types/Horizon'
import type { Combined } from './types/Combined'
import type { Leaf } from './types/Leaf'
import type { LeafAnswer } from './types/LeafAnswer'
import type { Sampling } from './types/Sampling'
import type { Split } from './types/Split'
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
}

/** What a worker is asked: a whole search within a cap, or a step of a split one. `sampling`
 *  (a `Sampling` as JSON) for an estimate, none for the exact search; `max`: the most
 *  positions it may search (none: no cap). */
export type AnalysisTask =
  /** The reply is an `Attempt`. */
  | { kind: 'attempt'; sampling?: string; max?: number }
  | { kind: 'split'; target: number; sampling?: string }
  /** `leaf`: a `Leaf` as JSON. The reply is a `LeafAnswer`. */
  | { kind: 'leaf'; leaf: string; sampling?: string; max?: number }
  /** `leaves`: the split's `Leaf[]` as JSON; `answers`: each one's `LeafAnswer` (`null` while
   *  it has none), a JSON array. The reply is a `Combined`. */
  | { kind: 'combine'; depth: number; leaves: string; answers: string; sampling?: string }

/** A message sent to a worker. */
export type AnalysisMessage = OddsJob & AnalysisTask & { id: number }
/** A worker's answer, as JSON (an `Attempt`, `Split`, `LeafAnswer` or `Combined` by the
 *  task), or why it failed. */
export type AnalysisReply = { id: number; json: string } | { id: number; error: string }

/** What the runner needs of a worker (a Web Worker, or a stand-in). */
export interface WorkerLike {
  postMessage(message: AnalysisMessage): void
  onmessage: ((e: { data: AnalysisReply }) => void) | null
  onerror: ((e: { message?: string }) => void) | null
  terminate(): void
}

/** A worker's answer to a message, with the WASM loaded: JSON, or it throws. */
export function answerMessage(m: AnalysisMessage): string {
  const args = [m.record, m.node, m.goal, m.horizon, m.cards, m.going] as const
  switch (m.kind) {
    case 'attempt':
      return wasm.attempt(...args, m.sampling, m.max)
    case 'split':
      return wasm.split(...args, m.sampling, m.target)
    case 'leaf':
      return wasm.solve_leaf(...args, m.sampling, m.leaf, m.max)
    case 'combine':
      return wasm.combine(...args, m.sampling, m.depth, m.leaves, m.answers)
  }
}

export interface RunEvents {
  /** The run's workers took it. */
  onStart(): void
  onDone(answer: GoalAnswer): void
  onError(message: string): void
}

export interface AnalysisRunner {
  /** Queues a run. Returns its Cancel: a waiting run leaves the queue, a running one's workers
   *  stop. A cancelled run sends no more events. */
  run(job: OddsJob, events: RunEvents): () => void
  /** Stops every run and worker (leaving the page). */
  dispose(): void
}

/** Subproblems a split asks for, per worker: enough that a big one doesn't leave the other
 *  workers idle for long. */
const SUBPROBLEMS_PER_WORKER = 8

/** The budget (docs/solver.md, "Estimates"): a goal answers in about 10 s on the owner's
 *  desktop with all workers. Counted in positions searched, not seconds, so a goal gets the
 *  same answer on every machine. Tuned from the WASM in 8 Node workers on this PC (about
 *  20,000 to 35,000 positions a second a worker; ROADMAP.md, M6 20); to retune after the
 *  owner's browser timings. */
export const BUDGET = {
  /** One exact search before splitting: small goals end here, with no split's overhead
   *  (under half a second). */
  first: 20_000,
  /** The exact search split: the most positions a subproblem may take (a few seconds on one
   *  worker), and all of them together (about 2 s on 8). */
  exact: { leaf: 100_000, total: 400_000 },
  /** An estimate but the last: the same (about 6 s on 8). */
  estimate: { leaf: 300_000, total: 1_200_000 },
}

/** Once the exact search is too big, estimates tried in turn: chance steps with more than
 *  `above` outcomes searched over `samples` of them drawn by their chance (a quarter as many
 *  under another such step). The second is cheaper, with a wider margin, and has no cap, so
 *  every goal gets an answer. */
export const ESTIMATES: Sampling[] = [
  { above: 64, samples: 48 },
  { above: 64, samples: 12 },
]

/** One try at a goal: exact or an estimate (`sampling`), within a cap. */
interface Try {
  sampling?: string
  /** The most positions a subproblem, and all of them, may take (Infinity: no cap). */
  leaf: number
  total: number
}

/** The tries for a goal, in order: exact, then each estimate, the last without a cap. */
function tries(): Try[] {
  const estimates = ESTIMATES.map((sampling, i) => ({
    sampling: JSON.stringify(sampling),
    ...(i === ESTIMATES.length - 1 ? { leaf: Infinity, total: Infinity } : BUDGET.estimate),
  }))
  return [{ ...BUDGET.exact }, ...estimates]
}

/** A cap as a worker takes it: none for Infinity. */
const cap = (n: number) => (Number.isFinite(n) ? Math.max(1, n) : undefined)

/** Workers for one run: one per core, at most 8 (each holds its own copy of the solver and
 *  its tables). */
export function poolSize(): number {
  const cores = typeof navigator === 'undefined' ? 1 : navigator.hardwareConcurrency || 1
  return Math.max(1, Math.min(cores, 8))
}

interface Pending {
  job: OddsJob
  events: RunEvents
}

interface Slot {
  worker?: WorkerLike
  /** The message it's working on, and what to do with the reply. */
  task?: { id: number; reply(json: string): void }
}

/** A runner over `workers` workers made by `spawn`. */
export function createAnalysisRunner(spawn: () => WorkerLike, workers = 1): AnalysisRunner {
  const slots: Slot[] = Array.from({ length: workers }, () => ({}))
  let queue: Pending[] = []
  let current: Pending | undefined
  let nextId = 0

  const stop = (slot: Slot) => {
    slot.worker?.terminate()
    slot.worker = undefined
    slot.task = undefined
  }

  /** Ends the current run: its busy workers stop, and the next run starts. */
  const end = (then: () => void) => {
    for (const slot of slots) if (slot.task) stop(slot)
    current = undefined
    then()
    pump()
  }

  const workerFor = (slot: Slot): WorkerLike => {
    if (slot.worker) return slot.worker
    const worker = spawn()
    worker.onmessage = ({ data }) => {
      const task = slot.task
      if (!task || slot.worker !== worker || data.id !== task.id) return
      slot.task = undefined
      if ('json' in data) task.reply(data.json)
      else {
        const run = current
        end(() => run?.events.onError(data.error))
      }
    }
    worker.onerror = (e) => {
      if (slot.worker !== worker) return
      const run = slot.task ? current : undefined
      // A worker that failed outside a run (it couldn't load) is replaced for the next one.
      stop(slot)
      if (run) end(() => run.events.onError(e.message || 'The run failed'))
    }
    slot.worker = worker
    return worker
  }

  const post = (slot: Slot, run: Pending, task: AnalysisTask, reply: (json: string) => void) => {
    const id = nextId++
    slot.task = { id, reply }
    workerFor(slot).postMessage({ ...run.job, ...task, id })
  }

  const done = (run: Pending, answer: GoalAnswer) => end(() => run.events.onDone(answer))

  /** With one worker: each try as one search, until one fits its cap. */
  const alone = (run: Pending, plan: Try[], at: number) => {
    const t = plan[at]
    post(slots[0], run, { kind: 'attempt', sampling: t.sampling, max: cap(t.total) }, (json) => {
      const attempt = JSON.parse(json) as Attempt
      if (attempt.kind === 'answer') done(run, attempt.answer)
      else alone(run, plan, at + 1)
    })
  }

  /** With many: the try split into subproblems across the pool; past its cap, the next. */
  const split = (run: Pending, plan: Try[], at: number) => {
    const t = plan[at]
    const target = workers * SUBPROBLEMS_PER_WORKER
    post(slots[0], run, { kind: 'split', target, sampling: t.sampling }, (json) => {
      const planned = JSON.parse(json) as Split
      if (planned.kind === 'alreadyTrue') done(run, { kind: 'alreadyTrue' })
      else solve(run, planned.depth, planned.leaves, t, () => split(run, plan, at + 1))
    })
  }

  /** The subproblems through the pool: each free worker takes the first one still needed. After
   *  an answer sure to reach the goal (only those can make others unneeded), and when none is
   *  left, a worker combines the answers so far: the answer, or the subproblems still needed
   *  (workers on the others stop). Past the try's cap (a subproblem's, or all of theirs), every
   *  worker stops and `tooBig` runs the next try. */
  const solve = (run: Pending, depth: number, leaves: Leaf[], t: Try, tooBig: () => void) => {
    // Kept as sent: parsing and writing them again could change a number's last digit.
    const answers: (string | undefined)[] = leaves.map(() => undefined)
    const all = JSON.stringify(leaves)
    let needed = new Set(leaves.keys())
    const running = new Map<Slot, number>()
    let combining = false
    let again = false
    let used = 0
    const next = () =>
      leaves.findIndex(
        (_, i) => needed.has(i) && answers[i] === undefined && ![...running.values()].includes(i),
      )
    const nothingLeft = () => next() < 0 && running.size === 0
    const fill = () => {
      for (const slot of slots) if (!slot.task) take(slot)
    }
    const over = () => {
      for (const slot of slots) if (slot.task) stop(slot)
      tooBig()
    }
    const take = (slot: Slot) => {
      const i = next()
      if (i < 0) return
      running.set(slot, i)
      const max = cap(Math.min(t.leaf, t.total - used))
      const task = { kind: 'leaf' as const, leaf: JSON.stringify(leaves[i]), sampling: t.sampling, max }
      post(slot, run, task, (json) => {
        running.delete(slot)
        const answer = JSON.parse(json) as LeafAnswer
        if (answer.kind === 'failed' && answer.tooBig) return over()
        if (answer.kind === 'solved') used += answer.positions
        if (used > t.total) return over()
        answers[i] = json
        const sure = answer.kind === 'solved' && answer.odds === 1
        if (sure || again || nothingLeft()) combine(slot)
        fill()
      })
    }
    const combine = (slot: Slot) => {
      if (combining) {
        again = true
        return
      }
      combining = true
      again = false
      const soFar = `[${answers.map((a) => a ?? 'null').join(',')}]`
      const task = { kind: 'combine' as const, depth, leaves: all, answers: soFar, sampling: t.sampling }
      post(slot, run, task, (json) => {
        combining = false
        const combined = JSON.parse(json) as Combined
        if (combined.kind === 'answer') return done(run, combined.answer)
        needed = new Set(combined.leaves)
        for (const [other, i] of running)
          if (!needed.has(i)) {
            stop(other)
            running.delete(other)
          }
        if (again || nothingLeft()) combine(slot)
        fill()
      })
    }
    if (leaves.length === 0) combine(slots[0])
    else fill()
  }

  function pump() {
    if (current) return
    const run = queue.shift()
    if (!run) return
    current = run
    run.events.onStart()
    const plan = tries()
    if (workers === 1) return alone(run, plan, 0)
    // A small goal ends in one search, with no split's overhead.
    post(slots[0], run, { kind: 'attempt', max: BUDGET.first }, (json) => {
      const attempt = JSON.parse(json) as Attempt
      if (attempt.kind === 'answer') done(run, attempt.answer)
      else split(run, plan, 0)
    })
  }

  return {
    run(job, events) {
      const run = { job, events }
      queue.push(run)
      pump()
      return () => {
        queue = queue.filter((r) => r !== run)
        if (current === run) end(() => {})
      }
    },
    dispose() {
      queue = []
      current = undefined
      for (const slot of slots) stop(slot)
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

/** The page's runner: a pool of Web Workers in the browser, the main thread where there are
 *  none. */
export function analysisRunner(): AnalysisRunner {
  return createAnalysisRunner(
    () =>
      typeof Worker === 'undefined'
        ? inThread()
        : (new Worker(new URL('./analysisWorker.ts', import.meta.url), {
            type: 'module',
          }) as unknown as WorkerLike),
    poolSize(),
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
