// The outs line on the Analysis tab (docs/solver.md, "Outs"), with the run stubbed: a fake
// Worker takes it and the test answers with the line rules' answer for "Riolu in hand", Solrock
// Active and Lunatone on the Bench with Lunar Cycle still to use (`solver-lunar-cycle-board.json`,
// `solver-lunar-cycle-answer.json`, kept by the solver's tests).
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import board from '../../../solver/tests/fixtures/solver-lunar-cycle-board.json?raw'
import lunarCycleAnswer from '../../../solver/tests/fixtures/solver-lunar-cycle-answer.json?raw'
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
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(board), notes: [] } }),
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

describe('the outs line', () => {
  it('lists the card an out requires like any other out', async () => {
    render(
      <MemoryRouter initialEntries={['/replay']}>
        <App />
      </MemoryRouter>,
    )
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(screen.getByRole('slider', { name: 'Action' }), { key: 'End' })
    fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })

    const select = within(sheet).getAllByRole('combobox', { name: 'Card or group' }).at(-1)!
    const option = within(select).getByRole('option', { name: 'Riolu' }) as HTMLOptionElement
    fireEvent.change(select, { target: { value: option.value } })
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    answer(JSON.parse(lunarCycleAnswer) as GoalAnswer)

    // Riolu, and the Basic Fighting Energy Lunar Cycle discards: no "for what".
    const card = within(sheet).getAllByRole('article')[0]
    const outs = within(card)
      .getByText(/^Outs \(/)
      .closest('details')!
    expect(outs).toHaveTextContent(/Outs \(2.*\)Riolu.*, Basic Fighting Energy$/)
  })
})
