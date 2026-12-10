// An In play count goal end to end through the real WASM solver (ticket M6b 36). The fixture is
// written by the solver's tests (`in_play_counts.rs`, `the_web_fixture_of_a_count_board_is_current`):
// going second, Makuhita Active, a Riolu on the Bench, Poké Pad in the hand and a Riolu in the
// deck, the prizes known. "At least 2 Riolu in play": Poké Pad finds the second, benched.
// A file of its own, since the card data loads once per file.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import countBoard from '../../../solver/tests/fixtures/solver-in-play-count-board.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

/** Real searches on a busy machine (the whole suite at once) can take a few seconds. */
const slow = { timeout: 5000 }

describe('an In play count goal', () => {
  it('shows odds for 2 Riolu in play', async () => {
    localStorage.setItem(
      'porytools.replay.session',
      JSON.stringify({ kind: 'study', study: { record: JSON.parse(countBoard), notes: [] } }),
    )
    render(
      <MemoryRouter initialEntries={['/replay']}>
        <App />
      </MemoryRouter>,
    )
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })
    const choose = (name: string, label: string | RegExp) => {
      const select = within(sheet).getAllByRole('combobox', { name }).at(-1)!
      const option = within(select).getByRole('option', { name: label }) as HTMLOptionElement
      fireEvent.change(select, { target: { value: option.value } })
    }
    choose('Part', 'In play')
    choose('Card or group', /^Riolu/)
    choose('How many', '2')
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    const card = within(sheet).getAllByRole('article')[0]
    expect(card).toHaveTextContent('At least 2 Riolu in play')
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('Play Poké Pad')
    expect(card).not.toHaveTextContent('Not available yet')
  }, 20_000)
})
