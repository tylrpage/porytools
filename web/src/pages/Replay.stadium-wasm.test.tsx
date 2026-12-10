// A Stadium in play goal end to end through the real WASM solver (ticket M6b 37). The fixture is
// written by the solver's tests (`stadium_in_play.rs`, `the_web_fixture_of_a_stadium_board_is_current`):
// going second, Makuhita Active, Festival Grounds in the hand and the one Nighttime Mine
// discarded, the prizes known. "Festival Grounds in play" is 100%; "Nighttime Mine in play" is
// 0% and names it. A file of its own, since the card data loads once per file.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import stadiumBoard from '../../../solver/tests/fixtures/solver-stadium-board.json?raw'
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

/** The analysis sheet at the board's last node, after finding odds for "`stadium` in play". */
async function stadiumGoal(stadium: string) {
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(stadiumBoard), notes: [] } }),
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
  choose('Card or group', new RegExp(`^${stadium}`))
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
  return within(sheet).getAllByRole('article')[0]
}

describe('a Stadium in play goal', () => {
  it('shows odds for Festival Grounds in play', async () => {
    const card = await stadiumGoal('Festival Grounds')
    expect(card).toHaveTextContent('Festival Grounds in play')
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('Play Festival Grounds')
    expect(card).not.toHaveTextContent('Not available yet')
  }, 20_000)

  it('names the Stadium with no way left', async () => {
    const card = await stadiumGoal('Nighttime Mine')
    expect(await within(card).findByText('0%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('No way to get Nighttime Mine into play this turn')
  }, 20_000)
})
