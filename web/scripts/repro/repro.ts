// Reproduces an Analysis report: the JSON a player copies with "Report issue" or "Copy error"
// (format `porytools-feedback`, web/src/replay/feedback.ts). It decodes the report's Study,
// builds the job the Replay page sends the solver for the report's goal (with the page's own
// code, `src/replay/goalJob.ts`), writes it as a job file, and reruns it in WASM to compare
// with what the report says. The Rust side reads the job file (`solver/tests/report.rs`).
//
//   node scripts/repro/repro.ts <report.json> [<job.json>]
//
// The job file defaults to the report's path with `.job.json` in place of `.json`.
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import { analysisCards, type OddsJob } from '../../src/game/analysis.ts'
import { lineThrough } from '../../src/game/replay.ts'
import { loadSolver, type State } from '../../src/game/solver.ts'
import type { Attempt } from '../../src/game/types/Attempt'
import * as wasm from '../../src/game/wasm/porytools_solver.js'
import { analysisEntries, analysisFrom, goalRunSpec } from '../../src/replay/goalJob.ts'
import { decodeStudy, type StudyGoal } from '../../src/replay/study.ts'

/** A report, as `feedbackJson` writes it. */
interface Report {
  format: string
  version: number
  node: number | null
  turn: string
  goal: Omit<StudyGoal, 'id' | 'note'>
  goalText: string
  answer: { odds: number; line: string[] } | null
  error?: string
  feedback: string
  study: string
}

/** What `solver/tests/report.rs` reads: the page's job, and what the report says. */
interface JobFile {
  format: 'porytools-report-job'
  version: 1
  job: OddsJob
  /** The report's own fields, for the test's expected values and the reader. */
  report: {
    turn: string
    goalText: string
    answer: { odds: number; line: string[] } | null
    error: string | null
    feedback: string
  }
}

const web = join(dirname(fileURLToPath(import.meta.url)), '..', '..')

function fail(message: string): never {
  console.error(message)
  process.exit(1)
}

const [reportPath, outPath = reportPath?.replace(/\.json$/, '') + '.job.json'] =
  process.argv.slice(2)
if (!reportPath) fail('Usage: node scripts/repro/repro.ts <report.json> [<job.json>]')

const report = JSON.parse(readFileSync(reportPath, 'utf8')) as Report
if (report.format !== 'porytools-feedback')
  fail(`Not a porytools-feedback report: ${report.format}`)
if (report.version !== 1) fail(`Report version ${report.version}: this script reads version 1`)

const decoded = decodeStudy(report.study)
if ('error' in decoded) fail(`The report's Study doesn't decode: ${decoded.error}`)
const { record } = decoded.study

const wasmBytes = readFileSync(join(web, 'src/game/wasm/porytools_solver_bg.wasm'))
const solver = await loadSolver(wasmBytes)
const db = new CardDb(
  JSON.parse(readFileSync(join(web, 'public/data/cards.json'), 'utf8')) as CardData,
)

// The main line and its states, as the page folds them.
const line = lineThrough(record)
const states: State[] = [solver.fold({ ...record, nodes: [] })]
for (const node of line) states.push(solver.fold(record, node))

const goal: StudyGoal = { ...report.goal, id: 0 }
const from = analysisFrom(record, line, states, goal.node)
const entries = analysisEntries(db, record, from.state, from.analyst)
const spec = goalRunSpec(db, solver, record, from, entries, goal, analysisCards(db, record))
if (!spec) fail(`The goal doesn't run at node ${goal.node} (no analyst there, or not available)`)

const file: JobFile = {
  format: 'porytools-report-job',
  version: 1,
  job: spec.job,
  report: {
    turn: report.turn,
    goalText: report.goalText,
    answer: report.answer,
    error: report.error ?? null,
    feedback: report.feedback,
  },
}
writeFileSync(outPath, JSON.stringify(file, null, 2) + '\n')

// Rerun it as the worker does (no position cap: the report's own run had the page's).
const { job } = spec
let now: string
try {
  const attempt = JSON.parse(
    wasm.line_tree(job.record, job.node, job.goal, job.horizon, job.cards, job.going, undefined),
  ) as Attempt
  now =
    attempt.kind === 'answer'
      ? attempt.answer.kind === 'odds'
        ? `odds ${attempt.answer.odds}`
        : 'odds 1' // the report says Already true here as odds 1
      : attempt.kind
} catch (e) {
  now = `error: ${(e as Error).message}`
}
const then =
  report.error !== undefined
    ? `error: ${report.error}`
    : report.answer
      ? `odds ${report.answer.odds}`
      : 'too big for now'

console.log(`Report: ${report.goalText} (${report.turn}, node ${goal.node})`)
console.log(`Job:    node ${job.node ?? 'start'}, ${job.horizon}, goal ${job.goal}`)
console.log(`Then:   ${then}`)
console.log(`Now:    ${now}`)
console.log(`Same:   ${then === now ? 'yes' : 'no'}`)
if (report.feedback) console.log(`Player: ${report.feedback}`)
console.log(`Wrote ${outPath}`)
