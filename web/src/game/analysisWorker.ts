// A Web Worker for the solver's odds and line tree (`analysisRunner` in analysis.ts): one
// message at a time (a whole run, or a step of a split one), with its own copy of the WASM
// solver. Messages: `AnalysisMessage` in, `AnalysisReply` out.
import { answerMessage, type AnalysisMessage, type AnalysisReply } from './analysis.ts'
import init from './wasm/porytools_solver.js'

// The DOM types describe `self` as a window; a worker's is a smaller thing.
const scope = self as unknown as {
  onmessage: ((e: MessageEvent<AnalysisMessage>) => void) | null
  postMessage(reply: AnalysisReply): void
}

const ready = init()

scope.onmessage = async ({ data: m }) => {
  try {
    await ready
    scope.postMessage({ id: m.id, json: answerMessage(m) })
  } catch (e) {
    scope.postMessage({ id: m.id, error: (e as Error).message ?? String(e) })
  }
}
