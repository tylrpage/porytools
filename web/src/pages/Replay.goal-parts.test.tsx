// The goal builder's parts (docs/replay-viewer.md, "The goal builder"): it offers In hand only
// (M6a, docs/solver.md, "Scope"), while a goal of another part saved in a Study still opens,
// reads in words, runs nothing and reopens on Edit as it was set. Runs are stubbed like
// Replay.analysis.test.tsx. The record is the solver's tiny-deck game at your turn 1 after
// the draw: Riolu, Makuhita, Mega Lucario ex, Hariyama, Basic Fighting Energy, Ultra Ball and
// Poké Pad.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import { decodeStudy, encodeStudy, type Study, type StudyGoal } from '../replay/study.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

/** A Study on the tiny-deck game with these goals, at its last node (9). */
const seed = (...goals: Omit<StudyGoal, 'id' | 'node'>[]) =>
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({
      kind: 'study',
      study: {
        record: JSON.parse(tinyDeck),
        notes: [],
        goals: goals.map((g, id) => ({ ...g, id, node: 9 })),
      },
    }),
  )

beforeEach(() => {
  FakeWorker.all = []
  localStorage.clear()
  seed()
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

describe('the builder', () => {
  it('offers In hand only', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    expect(optionsOf(last(sheet, 'Part'))).toEqual(['In hand'])
  })
})

describe('a stored Can attack goal', () => {
  const stored = (pokemon: string, attack: string) => ({
    rows: [[{ part: 'canAttack' as const, pokemon, attack }]],
    horizon: 'thisTurn' as const,
  })

  it('opens in words and runs nothing', async () => {
    seed(stored('Makuhita', 'Confront'))
    await renderReplay()
    const sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('Makuhita can attack with Confront')
    expect(goalCards(sheet)[0]).toHaveTextContent('Not available yet')
    expect(running()).toHaveLength(0)
  })

  it('reopens on Edit as it was set, its Pokémon and attacks from your deck', async () => {
    seed(stored('Mega Lucario ex', 'Mega Brave'))
    await renderReplay()
    const sheet = openAnalysis()
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(optionsOf(last(form, 'Part'))).toEqual(['In hand', 'Can attack'])
    expect(last(form, 'Part').selectedOptions[0].textContent).toBe('Can attack')
    expect(last(form, 'Pokémon').selectedOptions[0].textContent).toBe('Mega Lucario ex')
    expect(last(form, 'Attack').selectedOptions[0].textContent).toBe('Mega Brave')
    expect(optionsOf(last(form, 'Pokémon'))).toHaveLength(4)
    choose(form, 'Pokémon', 'Makuhita')
    expect(optionsOf(last(form, 'Attack'))).toEqual(['Corkscrew Punch', 'Confront'])
    choose(form, 'Attack', 'Confront')
    find(sheet)
    expect(goalCards(sheet)[0]).toHaveTextContent('Makuhita can attack with Confront')
    expect(running()).toHaveLength(0)
  })
})

describe('a stored Energy attached goal', () => {
  it('opens in words, with Any counting every Energy, and reopens on Edit', async () => {
    seed(
      {
        rows: [[{ part: 'energyAttached', pokemon: 'Riolu', energy: 'Fighting', atLeast: 2 }]],
        horizon: 'thisTurn',
      },
      {
        rows: [[{ part: 'energyAttached', pokemon: 'Makuhita', energy: null, atLeast: 1 }]],
        horizon: 'thisTurn',
      },
    )
    await renderReplay()
    const sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 2 Fighting Energy on Riolu')
    expect(goalCards(sheet)[1]).toHaveTextContent('At least 1 Energy on Makuhita')
    expect(running()).toHaveLength(0)
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(optionsOf(last(form, 'Energy type'))).toEqual(['Any', 'Fighting'])
    expect(last(form, 'Energy type').selectedOptions[0].textContent).toBe('Fighting')
    expect(last(form, 'How many')).toHaveValue('2')
    expect(last(form, 'Pokémon').selectedOptions[0].textContent).toBe('Riolu')
  })
})

describe('a stored In play goal', () => {
  it('opens in words, and reopens on Edit with where and its group', async () => {
    seed({
      rows: [[{ part: 'inPlay', key: 'custom-1', atLeast: 2, where: 'bench' }]],
      groups: [{ key: 'custom-1', name: 'Basics', cards: ['MEG-76', 'MEG-72'] }],
      horizon: 'thisTurn',
    })
    await renderReplay()
    const sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 2 Basics on the Bench')
    expect(goalCards(sheet)[0]).toHaveTextContent('Not available yet')
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(optionsOf(last(form, 'Where'))).toEqual(['In play', 'Active', 'On the Bench'])
    expect(last(form, 'Where').selectedOptions[0].textContent).toBe('On the Bench')
    expect(last(form, 'Card or group').selectedOptions[0].textContent).toBe('Basics')
    expect(running()).toHaveLength(0)
  })
})

describe('parts together', () => {
  it('a stored In hand and Can attack goal reads with and, and runs nothing', async () => {
    seed({
      rows: [
        [{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }],
        [{ part: 'canAttack', pokemon: 'Riolu', attack: 'Accelerating Stab' }],
      ],
      horizon: 'thisTurn',
    })
    await renderReplay()
    const sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent(' and Riolu can attack with Accelerating Stab')
    expect(running()).toHaveLength(0)
  })
})

describe('a group made with New group', () => {
  it('counts in an In hand goal, and the goal survives Copy Study', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    fireEvent.click(within(sheet).getByRole('button', { name: 'New group' }))
    const name = within(sheet).getByRole('textbox', { name: 'Group name' })
    fireEvent.change(name, { target: { value: 'Basics' } })
    fireEvent.click(within(sheet).getByRole('checkbox', { name: /Riolu/ }))
    fireEvent.click(within(sheet).getByRole('checkbox', { name: /Makuhita/ }))
    choose(sheet, 'Card or group', 'Basics')
    fireEvent.change(last(sheet, 'How many'), { target: { value: '2' } })
    find(sheet)
    const goal = sentGoal()
    expect(goal).toMatchObject({ part: 'inHand', atLeast: 2 })
    expect(goal.cards.prints).toEqual(expect.arrayContaining(['MEG-76', 'MEG-72']))
    expect(goal.cards.prints).not.toContain('MEG-77')
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 2 Basics in hand')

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
    expect(goalCards(openAnalysis())[0]).toHaveTextContent('At least 2 Basics in hand')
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
