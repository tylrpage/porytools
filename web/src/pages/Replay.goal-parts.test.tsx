// The goal builder's parts (docs/replay-viewer.md, "The goal builder"): In hand, In play, Can
// attack and Energy attached, combined by and / or (M6b 12). A goal of these kinds saved in a
// Study reads in words, runs, and reopens on Edit as it was set; one the line rules don't
// answer yet says "Not available yet". A 0% answer from a piece with no way says which. Runs
// are stubbed like Replay.analysis.test.tsx. The record is the solver's tiny-deck game at your
// turn 1 after the draw: Riolu, Makuhita, Mega Lucario ex, Hariyama, Basic Fighting Energy,
// Ultra Ball and Poké Pad.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, notAnsweredYet, running } from '../game/fakeAnalysisWorker.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer'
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
  it('offers the four parts', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    expect(optionsOf(last(sheet, 'Part'))).toEqual([
      'In hand',
      'In play',
      'Can attack',
      'Energy attached',
    ])
  })

  it('combines them: an and of an In hand part and an or of two Can attack parts', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    choose(sheet, 'Card or group', 'Ultra Ball')
    fireEvent.click(within(sheet).getByRole('button', { name: '+ And' }))
    choose(sheet, 'Part', 'Can attack')
    choose(sheet, 'Pokémon', 'Mega Lucario ex')
    choose(sheet, 'Attack', 'Mega Brave')
    fireEvent.click(within(sheet).getAllByRole('button', { name: '+ or' }).at(-1)!)
    choose(sheet, 'Part', 'Can attack')
    choose(sheet, 'Pokémon', 'Riolu')
    choose(sheet, 'Attack', 'Accelerating Stab')
    find(sheet)
    expect(sentGoal()).toMatchObject({
      part: 'and',
      parts: [
        { part: 'inHand', atLeast: 1 },
        {
          part: 'or',
          parts: [
            { part: 'canAttack', pokemon: 'Mega Lucario ex', attack: 'Mega Brave' },
            { part: 'canAttack', pokemon: 'Riolu', attack: 'Accelerating Stab' },
          ],
        },
      ],
    })
    expect(goalCards(sheet)[0]).toHaveTextContent(
      'At least 1 Ultra Ball in hand and (Mega Lucario ex can attack with Mega Brave or Riolu can attack with Accelerating Stab)',
    )
  })
})

describe('a stored Can attack goal', () => {
  const stored = (pokemon: string, attack: string) => ({
    rows: [[{ part: 'canAttack' as const, pokemon, attack }]],
    horizon: 'thisTurn' as const,
  })

  it('opens in words and reruns', async () => {
    seed(stored('Makuhita', 'Confront'))
    await renderReplay()
    const sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('Makuhita can attack with Confront')
    expect(goalCards(sheet)[0]).not.toHaveTextContent('Not available yet')
    expect(sentGoal()).toEqual({ part: 'canAttack', pokemon: 'Makuhita', attack: 'Confront' })
  })

  it('reopens on Edit as it was set, its Pokémon and attacks from your deck', async () => {
    seed(stored('Mega Lucario ex', 'Mega Brave'))
    await renderReplay()
    const sheet = openAnalysis()
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(last(form, 'Part').selectedOptions[0].textContent).toBe('Can attack')
    expect(last(form, 'Pokémon').selectedOptions[0].textContent).toBe('Mega Lucario ex')
    expect(last(form, 'Attack').selectedOptions[0].textContent).toBe('Mega Brave')
    expect(optionsOf(last(form, 'Pokémon'))).toHaveLength(4)
    choose(form, 'Pokémon', 'Makuhita')
    expect(optionsOf(last(form, 'Attack'))).toEqual(['Corkscrew Punch', 'Confront'])
    choose(form, 'Attack', 'Confront')
    find(sheet)
    expect(goalCards(sheet)[0]).toHaveTextContent('Makuhita can attack with Confront')
    expect(sentGoal()).toEqual({ part: 'canAttack', pokemon: 'Makuhita', attack: 'Confront' })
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
    expect(sentGoal()).toEqual({
      part: 'energyAttached',
      pokemon: 'Riolu',
      energy: 'Fighting',
      atLeast: 2,
    })
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(optionsOf(last(form, 'Energy type'))).toEqual(['Any', 'Fighting'])
    expect(last(form, 'Energy type').selectedOptions[0].textContent).toBe('Fighting')
    expect(last(form, 'How many')).toHaveValue('2')
    expect(last(form, 'Pokémon').selectedOptions[0].textContent).toBe('Riolu')
  })

  it("says Not available yet when the line rules don't answer it, with no Report issue", async () => {
    seed({
      rows: [[{ part: 'energyAttached', pokemon: 'Riolu', energy: 'Fighting', atLeast: 2 }]],
      horizon: 'thisTurn',
    })
    await renderReplay()
    const sheet = openAnalysis()
    notAnsweredYet()
    expect(goalCards(sheet)[0]).toHaveTextContent('Not available yet')
    expect(within(goalCards(sheet)[0]).queryByRole('button', { name: 'Report issue' })).toBeNull()
  })
})

describe('a stored In play goal', () => {
  it('opens in words, runs, and reopens on Edit with where and its group', async () => {
    seed({
      rows: [[{ part: 'inPlay', key: 'custom-1', atLeast: 2, where: 'bench' }]],
      groups: [{ key: 'custom-1', name: 'Basics', cards: ['MEG-76', 'MEG-72'] }],
      horizon: 'thisTurn',
    })
    await renderReplay()
    const sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('At least 2 Basics on the Bench')
    expect(goalCards(sheet)[0]).not.toHaveTextContent('Not available yet')
    expect(sentGoal()).toMatchObject({ part: 'inPlay', atLeast: 2, place: 'bench' })
    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Edit' }))
    const form = within(sheet).getByRole('form', { name: 'Edit goal' })
    expect(optionsOf(last(form, 'Where'))).toEqual(['In play', 'Active', 'On the Bench'])
    expect(last(form, 'Where').selectedOptions[0].textContent).toBe('On the Bench')
    expect(last(form, 'Card or group').selectedOptions[0].textContent).toBe('Basics')
  })
})

describe('parts together', () => {
  it('a stored In hand and Can attack goal reads with and, and runs as an and', async () => {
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
    expect(sentGoal()).toMatchObject({
      part: 'and',
      parts: [
        { part: 'inHand' },
        { part: 'canAttack', pokemon: 'Riolu', attack: 'Accelerating Stab' },
      ],
    })
  })
})

describe('a 0% answer', () => {
  const zero = (extra: object) => ({ kind: 'odds', odds: 0, ...extra }) as unknown as GoalAnswer
  const canAttack = {
    rows: [[{ part: 'canAttack' as const, pokemon: 'Mega Lucario ex', attack: 'Mega Brave' }]],
    horizon: 'thisTurn' as const,
  }

  it('from a piece with no way says which', async () => {
    seed(canAttack)
    await renderReplay()
    const sheet = openAnalysis()
    answer(zero({ noWay: [{ name: 'Mega Lucario ex', piece: { piece: 'energy', units: 2 } }] }))
    expect(goalCards(sheet)[0]).toHaveTextContent(
      'No way to get 2 more Energy onto Mega Lucario ex this turn',
    )
  })

  it('names the Active and In play pieces in words too', async () => {
    seed(canAttack, canAttack)
    await renderReplay()
    const sheet = openAnalysis()
    answer(zero({ noWay: [{ name: 'Mega Lucario ex', piece: { piece: 'active' } }] }))
    answer(zero({ noWay: [{ name: 'Mega Lucario ex', piece: { piece: 'inPlay', count: 1 } }] }))
    expect(goalCards(sheet)[0]).toHaveTextContent(
      'No way to get Mega Lucario ex into the Active Spot this turn',
    )
    expect(goalCards(sheet)[1]).toHaveTextContent(
      'No way to get Mega Lucario ex into play this turn',
    )
  })

  it('names an In play piece with its number', async () => {
    seed(canAttack)
    await renderReplay()
    const sheet = openAnalysis()
    answer(zero({ noWay: [{ name: 'Riolu', piece: { piece: 'inPlay', count: 6 } }] }))
    expect(goalCards(sheet)[0]).toHaveTextContent('No way to get 6 Riolu into play this turn')
  })

  it('names an In hand piece with no way', async () => {
    const inHand = {
      rows: [[{ part: 'inHand' as const, key: 'card:ASC-113', atLeast: 1 }]],
      horizon: 'thisTurn' as const,
    }
    seed(inHand, inHand)
    await renderReplay()
    const sheet = openAnalysis()
    answer(zero({ noWay: [{ name: 'Solrock', piece: { piece: 'inHand', count: 1 } }] }))
    answer(zero({ noWay: [{ name: 'Solrock', piece: { piece: 'inHand', count: 2 } }] }))
    expect(goalCards(sheet)[0]).toHaveTextContent('No way to get Solrock into your hand this turn')
    expect(goalCards(sheet)[1]).toHaveTextContent(
      'No way to get 2 Solrock into your hand this turn',
    )
  })

  it('names the pieces that compete, each in its own words', async () => {
    seed(canAttack)
    await renderReplay()
    const sheet = openAnalysis()
    answer(
      zero({
        noWay: [
          { name: 'Mega Lucario ex', piece: { piece: 'energy', units: 1 } },
          { name: 'Riolu', piece: { piece: 'energy', units: 1 } },
          { name: 'Solrock', piece: { piece: 'inPlay', count: 1 } },
          { name: 'Makuhita', piece: { piece: 'active' } },
        ],
      }),
    )
    expect(goalCards(sheet)[0]).toHaveTextContent(
      'No way to get all of these this turn: 1 more Energy onto Mega Lucario ex, 1 more Energy onto Riolu, Solrock into play, Makuhita into the Active Spot.',
    )
  })

  it('words a group part as the goal does, by its name and place', async () => {
    const basics = {
      rows: [[{ part: 'inPlay' as const, key: 'custom-1', atLeast: 2, where: 'bench' as const }]],
      groups: [{ key: 'custom-1', name: 'Basics', cards: ['MEG-76', 'MEG-72'] }],
      horizon: 'thisTurn' as const,
    }
    const inHand = {
      rows: [
        [{ part: 'canAttack' as const, pokemon: 'Mega Lucario ex', attack: 'Mega Brave' }],
        [{ part: 'inHand' as const, key: 'custom-1', atLeast: 1 }],
      ],
      groups: [{ key: 'custom-1', name: 'Basics', cards: ['MEG-76', 'MEG-72'] }],
      horizon: 'thisTurn' as const,
    }
    seed(basics, inHand, basics)
    await renderReplay()
    const sheet = openAnalysis()
    const inPlay = (count: number, more: boolean) => ({ piece: 'inPlay', count, more })
    answer(zero({ noWay: [{ name: 'Riolu or Makuhita', part: 0, piece: inPlay(2, false) }] }))
    answer(
      zero({
        noWay: [{ name: 'Riolu or Makuhita', part: 1, piece: { piece: 'inHand', count: 1 } }],
      }),
    )
    answer(
      zero({
        noWay: [
          { name: 'Mega Lucario ex', part: 0, piece: { piece: 'energy', units: 1 } },
          { name: 'Riolu or Makuhita', part: 0, piece: inPlay(1, true) },
        ],
      }),
    )
    expect(goalCards(sheet)[0]).toHaveTextContent('No way to get 2 Basics onto the Bench this turn')
    expect(goalCards(sheet)[1]).toHaveTextContent('No way to get Basics into your hand this turn')
    expect(goalCards(sheet)[2]).toHaveTextContent(
      'No way to get all of these this turn: 1 more Energy onto Mega Lucario ex, 1 more Basics onto the Bench.',
    )
  })

  it('names how many more an In play count is missing', async () => {
    const riolu = {
      rows: [
        [{ part: 'inPlay' as const, key: 'card:MEG-76', atLeast: 3, where: 'inPlay' as const }],
      ],
      horizon: 'thisTurn' as const,
    }
    seed(riolu, riolu)
    await renderReplay()
    const sheet = openAnalysis()
    answer(
      zero({
        noWay: [{ name: 'Riolu', part: 0, piece: { piece: 'inPlay', count: 2, more: true } }],
      }),
    )
    answer(
      zero({
        noWay: [{ name: 'Riolu', part: 0, piece: { piece: 'inPlay', count: 3, more: false } }],
      }),
    )
    expect(goalCards(sheet)[0]).toHaveTextContent('No way to get 2 more Riolu into play this turn')
    expect(goalCards(sheet)[1]).toHaveTextContent('No way to get 3 Riolu into play this turn')
  })

  it('for another reason has no such line', async () => {
    seed(canAttack)
    await renderReplay()
    const sheet = openAnalysis()
    answer(zero({}))
    expect(goalCards(sheet)[0]).toHaveTextContent('0%')
    expect(goalCards(sheet)[0]).not.toHaveTextContent('No way to get')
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
