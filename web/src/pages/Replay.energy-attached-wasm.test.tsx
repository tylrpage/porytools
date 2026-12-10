// An Energy attached goal end to end through the real WASM solver (tickets M6b 23 and 32). The
// fixture is written by the solver's tests (`can_attack.rs`, `lucario`): going second, Riolu Active
// with a Psychic Energy, Mega Lucario ex on the Bench with one Fighting Energy, a Fighting
// Energy and Switch in hand, the prizes known. "At least 2 Fighting Energy on Mega Lucario ex"
// is one attachment short.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import board from '../../../solver/tests/fixtures/solver-can-attack-board.json?raw'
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

/** Opens the record at its last node and asks "at least `n` `energy` Energy on `pokemon`", after
 *  `first` fills the first part of an `and` when given. */
async function energyOn(
  record: string,
  n: string,
  energy: string,
  pokemon: string,
  first?: (choose: (name: string, label: string) => void) => void,
) {
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(record), notes: [] } }),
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
  const choose = (name: string, label: string) => {
    const select = within(sheet).getAllByRole('combobox', { name }).at(-1)!
    const option = within(select).getByRole('option', { name: label }) as HTMLOptionElement
    fireEvent.change(select, { target: { value: option.value } })
  }
  if (first) {
    first(choose)
    fireEvent.click(within(sheet).getByRole('button', { name: '+ And' }))
  }
  choose('Part', 'Energy attached')
  choose('Pokémon', pokemon)
  choose('Energy type', energy)
  choose('How many', n)
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
  return within(sheet).getAllByRole('article')[0]
}

describe('an Energy attached goal', () => {
  it('shows odds: the Fighting Energy attached to Mega Lucario ex', async () => {
    const card = await energyOn(board, '2', 'Fighting', 'Mega Lucario ex')
    expect(card).toHaveTextContent('At least 2 Fighting Energy on Mega Lucario ex')
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('Attach Basic Fighting Energy to Mega Lucario ex')
    expect(card).not.toHaveTextContent('Not available yet')
  }, 20_000)

  // Ticket M6b 32: a Can attack part and an Energy attached part on the same Pokémon fold into
  // one wanted Pokémon. Mega Brave {F}{F} and at least 2 Energy are both one Fighting short:
  // Switch, then the Fighting Energy pays both.
  it('shows odds for Can attack and Energy attached on the same Pokémon', async () => {
    const card = await energyOn(board, '2', 'Any', 'Mega Lucario ex', (choose) => {
      choose('Part', 'Can attack')
      choose('Pokémon', 'Mega Lucario ex')
      choose('Attack', 'Mega Brave')
    })
    expect(card).toHaveTextContent(
      'Mega Lucario ex can attack with Mega Brave and at least 2 Energy on Mega Lucario ex',
    )
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('Attach Basic Fighting Energy to Mega Lucario ex')
    expect(card).not.toHaveTextContent('Not available yet')
  }, 20_000)
})
