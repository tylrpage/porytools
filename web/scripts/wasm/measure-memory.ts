// By hand: the WASM memory one goal's run holds, to size the page's position cap and memory
// limit (docs/solver.md, "Running it"). Runs a report job file (solver/tests/fixtures/reports/)
// through the built WASM (`npm run wasm` first) in this process, a fresh module each time, and
// prints the positions, the outcome, the WASM memory at the end (it only grows, so it is the
// run's peak), the bytes a position and the time.
//
//   node scripts/wasm/measure-memory.ts <job.json> [cap] [thinning]
//
// cap: positions (default 1,000,000); thinning: all | noSearches | none (default noSearches,
// the page's).
import { readFileSync } from 'node:fs'
import { initSync, line_tree } from '../../src/game/wasm/porytools_solver.js'

const [file, capArg, thinning = 'noSearches'] = process.argv.slice(2)
if (!file) throw new Error('usage: measure-memory.ts <job.json> [cap] [thinning]')
const cap = Number((capArg ?? '1000000').replace(/[_,]/g, ''))
const wasm = initSync({
  module: readFileSync(new URL('../../src/game/wasm/porytools_solver_bg.wasm', import.meta.url)),
})
const { job } = JSON.parse(readFileSync(file, 'utf8')) as {
  job: {
    record: string
    node?: number
    goal: string
    horizon: string
    cards: string
    going?: string
  }
}
const started = performance.now()
const json = line_tree(
  job.record,
  job.node,
  job.goal,
  job.horizon,
  job.cards,
  job.going,
  thinning,
  cap,
  undefined,
  undefined,
)
const took = (performance.now() - started) / 1000
const attempt = JSON.parse(json) as {
  kind: string
  positions?: number
  answer?: { odds?: number }
  solver?: { tooBig?: { positions: number } }
}
const positions = attempt.positions ?? attempt.solver?.tooBig?.positions ?? 0
const memory = wasm.memory.buffer.byteLength
const outcome =
  attempt.kind === 'answer' ? `${((attempt.answer?.odds ?? 1) * 100).toFixed(6)}%` : attempt.kind
console.log(
  `${file.split(/[\\/]/).pop()}: ${outcome}, ${positions} positions, memory ${(memory / 1e6).toFixed(0)} MB ` +
    `(${(memory / Math.max(positions, 1)).toFixed(0)} bytes a position), JSON ${(json.length / 1e6).toFixed(1)} MB, ${took.toFixed(1)} s`,
)
