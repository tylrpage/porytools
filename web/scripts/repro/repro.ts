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
import type { GroupCards } from '../../src/game/types/GroupCards'
import type { SolverReport } from '../../src/game/types/SolverReport'
import * as wasm from '../../src/game/wasm/porytools_solver.js'
import { analysisEntries, analysisFrom, goalRunSpec } from '../../src/replay/goalJob.ts'
import type { ReportedSolver } from '../../src/replay/feedback.ts'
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
  /** The solver section (docs/solver.md, "The report's solver section"); older reports lack it. */
  solver?: ReportedSolver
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

/** The solver section in words: an error's NotExact and harmless stack, then each draw with
 *  the line to it, its harmless cards and stack, and each group with its source. */
function solverWords(db: CardDb, solver: SolverReport | ReportedSolver): string[] {
  const name = (print: string) => db.cardOfPrint(print)?.name ?? print
  const prints = (list: string[]) => (list.length ? list.map(name).join(', ') : 'none')
  const stack = (s: string[][]) => (s.length ? s.map((p) => `[${prints(p)}]`).join(' / ') : 'empty')
  const percent = (x: number) => `${(x * 100).toFixed(2)}%`
  const cards = (g: GroupCards[]) =>
    g.length
      ? g
          .map(
            (c) =>
              `${c.count} ${[...new Set(c.prints.map(name))].join(c.oneOf ? ' or ' : '/')}${c.search ? ' (by search)' : ''}`,
          )
          .join(', ')
      : 'no out'
  const out: string[] = []
  if (solver.notExact)
    out.push(`NotExact: ${solver.notExact.draw}'s draw counts ${solver.notExact.card} apart`)
  if (solver.harmless.length || solver.notExact)
    out.push(`Harmless stack at the error: ${stack(solver.harmless)}`)
  for (const draw of solver.draws) {
    const line = draw.line.length ? draw.line.join(' > ') : '(the node)'
    out.push(`${draw.kind} (${draw.card}) after ${line}`)
    out.push(`  harmless: ${prints(draw.harmless)}`)
    out.push(`  stack: ${stack(draw.stack)}`)
    for (const g of draw.groups) {
      const source =
        g.source.by === 'line'
          ? `line by ${g.source.rules.join(', ')}`
          : g.source.by === 'refused'
            ? `refused: ${g.source.card}, ${g.source.step} (${g.source.reason})`
            : 'ceiling 0'
      const example = g.example.kind === 'cards' ? prints(g.example.value) : g.example.value
      const thinning = g.thinning ? ` thinning ${g.thinning}` : ''
      out.push(
        `  * ${percent(g.chance)} chance, then ${percent(g.odds)}: ${cards(g.cards)}${thinning} | e.g. ${example} | ${source}`,
      )
    }
    const left = 'groupsLeft' in draw ? draw.groupsLeft : undefined
    if (left)
      out.push(`  * ${left.count} less likely groups left out, ${percent(left.chance)} chance`)
  }
  if ('drawsLeft' in solver && solver.drawsLeft) out.push(`${solver.drawsLeft} more draws left out`)
  return out
}

const web = join(dirname(fileURLToPath(import.meta.url)), '..', '..')

function fail(message: string): never {
  console.error(message)
  process.exit(1)
}

const [reportPath, outPath = reportPath?.replace(/\.json$/, '') + '.job.json'] =
  process.argv.slice(2)
if (!reportPath) fail('Usage: node scripts/repro/repro.ts <report.json> [<job.json>]')

// A file PowerShell wrote starts with a byte order mark, which JSON.parse refuses.
const report = JSON.parse(readFileSync(reportPath, 'utf8').replace(/^﻿/, '')) as Report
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

// A report from before the thinning option ran at "All thinning".
const goal: StudyGoal = { ...report.goal, id: 0, thinning: report.goal.thinning ?? 'all' }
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
let nowSolver: SolverReport | undefined
try {
  const attempt = JSON.parse(
    wasm.line_tree(
      job.record,
      job.node,
      job.goal,
      job.horizon,
      job.cards,
      job.going,
      job.thinning,
      undefined,
    ),
  ) as Attempt
  if (attempt.kind === 'answer' && attempt.answer.kind === 'odds') nowSolver = attempt.answer.solver
  if (attempt.kind === 'failed') nowSolver = attempt.solver
  now =
    attempt.kind === 'answer'
      ? attempt.answer.kind === 'odds'
        ? `odds ${attempt.answer.odds}`
        : 'odds 1' // the report says Already true here as odds 1
      : attempt.kind === 'failed'
        ? `error: ${attempt.message}`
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
console.log(
  `Job:    node ${job.node ?? 'start'}, ${job.horizon}, thinning ${job.thinning}, goal ${job.goal}`,
)
console.log(`Then:   ${then}`)
console.log(`Now:    ${now}`)
console.log(`Same:   ${then === now ? 'yes' : 'no'}`)
if (report.feedback) console.log(`Player: ${report.feedback}`)
for (const [label, section] of [
  ['Then', report.solver],
  ['Now', nowSolver],
] as const) {
  if (!section) continue
  console.log(`\nSolver (${label.toLowerCase()}):`)
  for (const line of solverWords(db, section)) console.log(line)
}
console.log(`Wrote ${outPath}`)
