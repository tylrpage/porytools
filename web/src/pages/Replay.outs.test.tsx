// The outs line on the Analysis tab (docs/solver.md, "Outs", the page's outs list) through the
// real WASM solver (no Worker under jsdom, so runs go on the main thread): "Riolu in hand",
// Solrock Active and Lunatone on the Bench with Lunar Cycle still to use, two Basic Fighting
// Energy in hand (`solver-lunar-cycle-board.json`, kept by the solver's tests).
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import board from '../../../solver/tests/fixtures/solver-lunar-cycle-board.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  localStorage.clear()
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(board), notes: [] } }),
  )
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

/** Real searches on a busy machine (the whole suite at once) can take a few seconds. */
const slow = { timeout: 5000 }

describe('the outs line', () => {
  it('lists the outs in the deck, in the hand and the Abilities in play in one list', async () => {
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

    const card = within(sheet).getAllByRole('article')[0]
    const summary = await within(card).findByText(/^Outs \(/, {}, slow)
    const outs = summary.closest('details')!
    // One list (owner, 2026-12-04): Riolu, the Basic Fighting Energy Lunar Cycle discards (in
    // the deck and in the hand, named once), and Lunar Cycle itself on the Lunatone in play, by
    // Ability and Pokémon: no "for what". Riolu (MEG-76) is supported: its Accelerating Stab
    // has a card file (an unsupported out: Replay.analysis-wasm.test.tsx).
    expect(summary).toHaveTextContent(/^Outs \(3\)$/)
    expect(outs).toHaveTextContent(
      /^Outs \(3\)Riolu, Basic Fighting Energy, Lunar Cycle \(Lunatone\)$/,
    )
  }, 20_000)
})
