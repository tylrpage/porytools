// A Can attack goal end to end through the real WASM solver (tickets M6b 12 and 33). The fixtures are
// written by the solver's tests (`can_attack.rs`, `lucario`): going second, Riolu Active with
// a Psychic Energy (Retreat Cost 2), Mega Lucario ex on the Bench with one Fighting Energy
// (Mega Brave {F}{F}), a Fighting Energy in hand and the prizes known.
// `solver-can-attack-board.json` has Switch in hand too; `solver-no-way-board.json` has no
// switching card, and the one attachment can't pay both the retreat and Mega Brave.
// `solver-enriching-last-board.json` (`can_attack.rs`, `punch_with_only_enriching`): Riolu
// (SCR-81, Punch {F}{C}) Active with a Fighting Energy, Enriching Energy the only Energy in hand.
// A file of its own, since the card data loads once per file.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import canAttackBoard from '../../../solver/tests/fixtures/solver-can-attack-board.json?raw'
import noWayBoard from '../../../solver/tests/fixtures/solver-no-way-board.json?raw'
import enrichingLastBoard from '../../../solver/tests/fixtures/solver-enriching-last-board.json?raw'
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

/** Opens the record at its last node and asks "Mega Lucario ex can attack with Mega Brave". */
async function megaBrave(record: string) {
  return canAttack(record, 'Mega Lucario ex', 'Mega Brave')
}

/** Opens the record at its last node and asks "`pokemon` can attack with `attack`", and the
 *  part `and` fills when given. */
async function canAttack(
  record: string,
  pokemon: string,
  attack: string,
  and?: (choose: (name: string, label: string | RegExp) => void) => void,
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
  const choose = (name: string, label: string | RegExp) => {
    const select = within(sheet).getAllByRole('combobox', { name }).at(-1)!
    const option = within(select).getByRole('option', { name: label }) as HTMLOptionElement
    fireEvent.change(select, { target: { value: option.value } })
  }
  choose('Part', 'Can attack')
  choose('Pokémon', pokemon)
  choose('Attack', attack)
  if (and) {
    fireEvent.click(within(sheet).getByRole('button', { name: '+ And' }))
    and(choose)
  }
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
  return within(sheet).getAllByRole('article')[0]
}

describe('a Can attack goal', () => {
  it('answers with Switch in hand: Switch, then the Energy onto Mega Lucario ex', async () => {
    const card = await megaBrave(canAttackBoard)
    expect(card).toHaveTextContent('Mega Lucario ex can attack with Mega Brave')
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('Play SwitchAttach Basic Fighting Energy to Mega Lucario ex')
    expect(card).not.toHaveTextContent('No way to get')
  }, 20_000)

  it('ends the line at Enriching Energy, goal reached, its draw after the goal not shown', async () => {
    // M6b 21: the draw comes once Punch is paid; no chance step, no summed "others" entry.
    const card = await canAttack(enrichingLastBoard, 'Riolu', 'Punch')
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    const tree = within(card).getByRole('list', { name: 'Line tree' })
    const rows = within(tree).getAllByRole('listitem')
    expect(rows.map((r) => r.textContent)).toEqual([
      'Attach Enriching Energy to Riolu',
      'Goal reached',
    ])
    expect(within(tree).queryByRole('combobox')).toBeNull()
    expect(tree).not.toHaveTextContent('others')
  }, 20_000)

  // Ticket M6b 33: an In play part on another Pokémon beside the Can attack part. Switch brings
  // Mega Lucario ex in and puts Riolu on the Bench, then the Fighting Energy pays Mega Brave.
  it('shows odds for Can attack and another Pokémon on the Bench', async () => {
    const card = await canAttack(canAttackBoard, 'Mega Lucario ex', 'Mega Brave', (choose) => {
      choose('Part', 'In play')
      choose('Card or group', /^Riolu/)
      choose('Where', 'On the Bench')
    })
    expect(card).toHaveTextContent('Mega Lucario ex can attack with Mega Brave and')
    expect(card).toHaveTextContent('Riolu on the Bench')
    expect(await within(card).findByText('100%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('Play SwitchAttach Basic Fighting Energy to Mega Lucario ex')
    expect(card).not.toHaveTextContent('Not available yet')
  }, 20_000)

  it('with no way to the Active Spot, says so under 0%', async () => {
    const card = await megaBrave(noWayBoard)
    expect(await within(card).findByText('0%', {}, slow)).toBeVisible()
    expect(card).toHaveTextContent('No way to get Mega Lucario ex into the Active Spot this turn')
  }, 20_000)
})
