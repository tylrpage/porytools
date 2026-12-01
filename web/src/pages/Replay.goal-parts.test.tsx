// The goal builder's parts beyond In hand (docs/replay-viewer.md, "The goal builder"), with
// the solver's runs stubbed like Replay.analysis.test.tsx. The record is the solver's
// tiny-deck game at your turn 1 after the draw: Riolu, Makuhita, Mega Lucario ex, Hariyama,
// Basic Fighting Energy, Ultra Ball and Poké Pad.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import { decodeStudy, encodeStudy, type Study } from '../replay/study.ts'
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
afterEach(() => vi.unstubAllGlobals())

const renderReplay = async () => {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(screen.getByRole('slider', { name: 'Action' }), { key: 'End' })
}

const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}

/** The last combobox of that name in the sheet (the newest row's). */
const last = (scope: HTMLElement, name: string) =>
  within(scope).getAllByRole('combobox', { name }).at(-1) as HTMLSelectElement
const optionsOf = (select: HTMLElement) =>
  within(select)
    .getAllByRole('option')
    .map((o) => o.textContent)
const choose = (scope: HTMLElement, name: string, label: string) => {
  const select = last(scope, name)
  const option = within(select).getByRole('option', { name: label }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}
const find = (sheet: HTMLElement) =>
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
const sentGoal = () => JSON.parse(running().at(-1)!.job.goal)
const goalCards = (sheet: HTMLElement) => within(sheet).queryAllByRole('article')

describe('the Can attack part', () => {
  it('picks a Pokémon name from your deck, then one of its attacks', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    expect(optionsOf(last(sheet, 'Part'))).toEqual([
      'In hand',
      'In play',
      'Can attack',
      'Energy attached',
    ])
    choose(sheet, 'Part', 'Can attack')
    const pokemon = optionsOf(last(sheet, 'Pokémon'))
    expect(pokemon).toEqual(
      expect.arrayContaining(['Riolu', 'Mega Lucario ex', 'Makuhita', 'Hariyama']),
    )
    expect(pokemon).toHaveLength(4)
    choose(sheet, 'Pokémon', 'Makuhita')
    expect(optionsOf(last(sheet, 'Attack'))).toEqual(['Corkscrew Punch', 'Confront'])
    choose(sheet, 'Attack', 'Confront')
    find(sheet)

    expect(sentGoal()).toEqual({ part: 'canAttack', pokemon: 'Makuhita', attack: 'Confront' })
    expect(goalCards(sheet)[0]).toHaveTextContent('Makuhita can attack with Confront')
  })

  it('reopens on Edit as it was set', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    choose(sheet, 'Part', 'Can attack')
    choose(sheet, 'Pokémon', 'Mega Lucario ex')
    choose(sheet, 'Attack', 'Mega Brave')
    find(sheet)
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(last(form, 'Part').selectedOptions[0].textContent).toBe('Can attack')
    expect(last(form, 'Pokémon').selectedOptions[0].textContent).toBe('Mega Lucario ex')
    expect(last(form, 'Attack').selectedOptions[0].textContent).toBe('Mega Brave')
  })
})

describe('the Energy attached part', () => {
  it('picks N, a type from your deck or Any, and a Pokémon name', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    choose(sheet, 'Part', 'Energy attached')
    expect(optionsOf(last(sheet, 'Energy type'))).toEqual(['Any', 'Fighting'])
    fireEvent.change(last(sheet, 'How many'), { target: { value: '2' } })
    choose(sheet, 'Energy type', 'Fighting')
    choose(sheet, 'Pokémon', 'Riolu')
    find(sheet)

    expect(sentGoal()).toEqual({
      part: 'energyAttached',
      pokemon: 'Riolu',
      energy: 'Fighting',
      atLeast: 2,
    })
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 2 Fighting Energy on Riolu')
  })

  it('with Any, counts every Energy', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    choose(sheet, 'Part', 'Energy attached')
    choose(sheet, 'Pokémon', 'Makuhita')
    find(sheet)
    expect(sentGoal()).toEqual({
      part: 'energyAttached',
      pokemon: 'Makuhita',
      energy: null,
      atLeast: 1,
    })
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 1 Energy on Makuhita')
  })
})

describe('parts together', () => {
  it('joins an In hand row and a Can attack row with and', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    choose(sheet, 'Card or group', 'Ultra Ball')
    fireEvent.click(within(sheet).getByRole('button', { name: '+ And' }))
    choose(sheet, 'Part', 'Can attack')
    choose(sheet, 'Pokémon', 'Riolu')
    find(sheet)
    const goal = sentGoal()
    expect(goal.part).toBe('and')
    expect(goal.parts[0]).toMatchObject({ part: 'inHand', atLeast: 1 })
    expect(goal.parts[1]).toEqual({
      part: 'canAttack',
      pokemon: 'Riolu',
      attack: 'Accelerating Stab',
    })
    expect(goalCards(sheet)[0]).toHaveTextContent(
      'At least 1 Ultra Ball in hand and Riolu can attack with Accelerating Stab',
    )
  })
})

describe('the In play part', () => {
  it('picks N of a card or group, and where: in play, Active or on the Bench', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    choose(sheet, 'Part', 'In play')
    expect(optionsOf(last(sheet, 'Where'))).toEqual(['In play', 'Active', 'On the Bench'])
    choose(sheet, 'Card or group', 'Mega Lucario ex')
    choose(sheet, 'Where', 'Active')
    find(sheet)
    const goal = sentGoal()
    expect(goal).toMatchObject({ part: 'inPlay', atLeast: 1, place: 'active' })
    expect(goal.cards.prints).toContain('MEG-77')
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 1 Mega Lucario ex Active')
  })

  it('counts a group made with New group, and a goal with it survives Copy Study', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    fireEvent.click(within(sheet).getByRole('button', { name: 'New group' }))
    const name = within(sheet).getByRole('textbox', { name: 'Group name' })
    fireEvent.change(name, { target: { value: 'Basics' } })
    fireEvent.click(within(sheet).getByRole('checkbox', { name: /Riolu/ }))
    fireEvent.click(within(sheet).getByRole('checkbox', { name: /Makuhita/ }))
    choose(sheet, 'Part', 'In play')
    choose(sheet, 'Card or group', 'Basics')
    fireEvent.change(last(sheet, 'How many'), { target: { value: '2' } })
    choose(sheet, 'Where', 'On the Bench')
    find(sheet)
    const goal = sentGoal()
    expect(goal).toMatchObject({ part: 'inPlay', atLeast: 2, place: 'bench' })
    expect(goal.cards.prints).toEqual(expect.arrayContaining(['MEG-76', 'MEG-72']))
    expect(goal.cards.prints).not.toContain('MEG-77')
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 2 Basics on the Bench')

    // Copy Study, then paste it: the goal reads and reruns the same.
    const saved = JSON.parse(localStorage.getItem('porytools.replay.session')!).study as Study
    const decoded = decodeStudy(encodeStudy(saved))
    if (!('study' in decoded)) throw new Error(decoded.error)
    expect(decoded.study.goals).toEqual(saved.goals)
    cleanup()
    FakeWorker.all = []
    localStorage.setItem(
      'porytools.replay.session',
      JSON.stringify({ kind: 'study', study: decoded.study }),
    )
    await renderReplay()
    expect(JSON.parse(running()[0].job.goal)).toEqual(goal)
    expect(goalCards(openAnalysis())[0]).toHaveTextContent('At least 2 Basics on the Bench')
  })

  it('Edit reopens the goal with its group', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    fireEvent.click(within(sheet).getByRole('button', { name: 'New group' }))
    fireEvent.click(within(sheet).getByRole('checkbox', { name: /Riolu/ }))
    choose(sheet, 'Card or group', 'Group 1')
    find(sheet)
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(last(form, 'Card or group').selectedOptions[0].textContent).toBe('Group 1')
    expect(within(form).getByRole('textbox', { name: 'Group name' })).toHaveValue('Group 1')
  })
})
