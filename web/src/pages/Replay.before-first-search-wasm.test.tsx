// A node before the player's first deck search, end to end through the real WASM solver
// (ticket M6a 09): the prizes are unknown, so the first search opens the Prizes chance, and the
// line shows it as a chance step. The fixture, `solver-before-first-search.json`, is written by
// the solver's tests (`unknown_prizes.rs`): going second, Fighting Gong in hand, 3 Riolu among
// the 22 unseen cards (6 of them prizes). A file of its own, since the card data loads once
// per file.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import beforeFirstSearch from '../../../solver/tests/fixtures/solver-before-first-search.json?raw'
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
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(beforeFirstSearch), notes: [] } }),
  )
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

/** Real searches on a busy machine (the whole suite at once) can take a few seconds. */
const slow = { timeout: 5000 }

describe('a node before the first deck search', () => {
  it('answers, with the Prizes chance as a chance step in the line', async () => {
    render(
      <MemoryRouter initialEntries={['/replay']}>
        <App />
      </MemoryRouter>,
    )
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })
    expect(sheet).not.toHaveTextContent('Not available yet')

    const select = within(sheet).getAllByRole('combobox', { name: 'Card or group' }).at(-1)!
    const riolu = within(select).getByRole('option', { name: 'Riolu' }) as HTMLOptionElement
    fireEvent.change(select, { target: { value: riolu.value } })
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))

    // Fighting Gong takes a Riolu unless all 3 are prized: 1 - C(19, 3) / C(22, 6) = 98.7%.
    const card = within(sheet).getAllByRole('article')[0]
    expect(await within(card).findByText('99%', {}, slow)).toBeVisible()
    // Its groups named by the goal cards they leave in the deck, with no example: the
    // example's cards would be the prizes.
    const picker = within(card).getByRole('combobox', { name: 'If your deck still has' })
    expect(
      within(picker)
        .getAllByRole('option')
        .map((o) => o.textContent),
    ).toEqual(['Riolu · 99% → 100%', 'No way to the goal · 1%'])
    expect(card).not.toHaveTextContent('For example')
  }, 20_000)
})
