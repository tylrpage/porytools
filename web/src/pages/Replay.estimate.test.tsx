// A goal too big to search exactly gets an estimate (docs/replay-viewer.md, "A result"): its
// number reads "About 62% (±2)", and its tree marks the chance steps worked out from some of
// their outcomes. Runs are stubbed: a fake Worker takes each run and the test answers it with
// the solver's own answer for the tiny-deck test game at your turn 1 (`solver-tiny-deck.json`),
// "Mega Lucario ex in hand", estimated from 8 of the prize sets.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { Attempt } from '../game/types/Attempt.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer.ts'
import * as wasm from '../game/wasm/porytools_solver.js'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  FakeWorker.all = []
  localStorage.clear()
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(tinyDeck), notes: [] } }),
  )
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson),
    ),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

async function goal() {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  const sheet = screen.getByRole('dialog', { name: 'Analysis' })
  const select = within(sheet).getAllByRole('combobox', { name: 'Card or group' }).at(-1)!
  const option = within(select).getByRole('option', {
    name: 'Mega Lucario ex',
  }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
  return sheet
}

/** The run's answer from the solver: exact, or estimated from `samples` draws. */
function solved(samples?: number): GoalAnswer {
  const [{ job }] = running()
  const sampling = samples ? JSON.stringify({ above: 2, samples }) : undefined
  const attempt = JSON.parse(
    wasm.attempt(job.record, job.node, job.goal, job.horizon, job.cards, job.going, sampling),
  ) as Attempt
  if (attempt.kind !== 'answer') throw new Error('too big')
  return attempt.answer
}

const odds = (sheet: HTMLElement) => sheet.querySelector('.goal-odds')!.textContent

describe('an estimate', () => {
  it('reads "About N% (±M)", and an exact answer reads as before', async () => {
    const sheet = await goal()
    const estimate = solved(8)
    expect(estimate.kind === 'odds' && estimate.margin).toBeGreaterThan(0)
    answer(estimate)
    expect(odds(sheet)).toMatch(/^About \d+% \(±\d+\)$/)

    fireEvent.click(within(sheet).getByRole('button', { name: 'Edit' }))
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    answer(solved())
    // 1 − C(6,4)/C(8,6): exact, so no "About".
    expect(odds(sheet)).toBe('46%')
  })

  it("marks the tree's sampled steps, each outcome with how many of the draws it was", async () => {
    const sheet = await goal()
    answer(solved(8))
    const tree = within(sheet).getByRole('list', { name: 'Line tree' })
    expect(within(tree).getByText('Your prizes · 8 picked by their chance')).toBeVisible()
    const rows = within(tree).getAllByRole('button', { name: / · \d of 8 · then / })
    expect(rows.length).toBeGreaterThan(0)
    expect(tree).toHaveTextContent(/Anything else · \d of 8 · 0%/)
  })
})
