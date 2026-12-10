// A Web Worker for the solver's odds and line tree (`analysisRunner` in analysis.ts): one
// message, a whole run, with its own copy of the WASM solver. Messages: `AnalysisMessage` in, `AnalysisReply` out.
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
    const json = answerMessage(m, (share) => scope.postMessage({ id: m.id, share }))
    scope.postMessage({ id: m.id, json })
  } catch (e) {
    scope.postMessage({ id: m.id, error: (e as Error).message ?? String(e) })
  }
}
