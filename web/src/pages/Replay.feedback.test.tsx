// "Report issue" on the Analysis tab (docs/solver.md, "Missed lines"): on every answer
// and on "Too big for now", never on "Not available yet". Runs are stubbed with a fake Worker.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, fail, FakeWorker, tooBig } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalOdds } from '../game/types/GoalOdds.ts'
import { decodeStudy, type StudyGoal } from '../replay/study.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const seed = (goals: StudyGoal[]) =>
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(tinyDeck), notes: [], goals } }),
  )

const written: string[] = []

beforeEach(() => {
  FakeWorker.all = []
  written.length = 0
  localStorage.clear()
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal('navigator', {
    ...navigator,
    clipboard: {
      writeText: (text: string) => {
        written.push(text)
        return Promise.resolve()
      },
    },
  })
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

const inHand: StudyGoal = {
  id: 0,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon: 'thisTurn',
}

async function open() {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}

const KNOW = 'Report issue'

describe('Report issue', () => {
  it('shows on an answer, and Copy puts the feedback JSON on the clipboard', async () => {
    seed([inHand])
    const sheet = await open()
    expect(within(sheet).queryByRole('button', { name: KNOW })).toBeNull()
    answer({ kind: 'odds', odds: 0.4567, notConsidered: ['MEG-131'] } as GoalOdds)
    fireEvent.click(within(sheet).getByRole('button', { name: KNOW }))
    const box = within(sheet).getByRole('textbox', {
      name: 'Please fill in what lines of play are missing, or what looks wrong',
    })
    fireEvent.change(box, { target: { value: 'Poké Pad first' } })
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    const json = JSON.parse(written[0])
    expect(json).toMatchObject({
      format: 'porytools-feedback',
      version: 1,
      node: 9,
      // The fixture is all-seeing, so the UI counts by player.
      turn: "Player 1's turn 1",
      goal: { node: 9, rows: inHand.rows, horizon: 'thisTurn' },
      goalText: expect.stringMatching(/in hand, this turn$/),
      answer: { odds: 0.4567, line: [] },
      notConsidered: ['Ultra Ball'],
      cardSupport: '1',
      feedback: 'Poké Pad first',
    })
    expect(json.goal).not.toHaveProperty('id')
    // The Study code opens the same game and goal.
    const decoded = decodeStudy(json.study)
    expect('study' in decoded && decoded.study.goals[0].rows).toEqual(inHand.rows)
  })

  it('an answer with a skipped line shows the note, and the feedback carries the skips', async () => {
    seed([inHand])
    const sheet = await open()
    const skip = { card: 'Ultra Ball', step: 'its discard', reason: 'TooFewPicks' }
    answer({ kind: 'odds', odds: 0.5, skipped: [skip] } as GoalOdds)
    expect(sheet).toHaveTextContent("1 line couldn't be checked: the odds may be low")
    fireEvent.click(within(sheet).getByRole('button', { name: KNOW }))
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    expect(JSON.parse(written[0]).skipped).toEqual([skip])
  })

  it('an answer without skips shows no note', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    expect(sheet).toHaveTextContent('50%')
    expect(sheet).not.toHaveTextContent("couldn't be checked")
  })

  it('shows on "Too big for now", with no answer and the widest draw in its solver section', async () => {
    seed([inHand])
    const sheet = await open()
    const tooBigReport = {
      widest: { card: "Lillie's Determination", drawn: 8, groups: 835778 },
      draws: 0,
      positions: 12,
    }
    tooBig({ draws: [], harmless: [], tooBig: tooBigReport })
    fireEvent.click(within(sheet).getByRole('button', { name: KNOW }))
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    const json = JSON.parse(written[0])
    expect(json.answer).toBeNull()
    expect(json.solver.tooBig).toEqual(tooBigReport)
  })

  it('shows on "Already true here"', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'alreadyTrue' } as GoalOdds)
    fireEvent.click(within(sheet).getByRole('button', { name: KNOW }))
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    expect(JSON.parse(written[0]).answer).toEqual({ odds: 1, line: [] })
  })

  it('on a failed run, Copy error puts the feedback JSON with the error on the clipboard', async () => {
    seed([inHand])
    const sheet = await open()
    fail('the engine refused a step of the line')
    expect(sheet).toHaveTextContent("Couldn't find the odds: the engine refused a step of the line")
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy error' }))
    await waitFor(() => expect(written).toHaveLength(1))
    const json = JSON.parse(written[0])
    expect(json).toMatchObject({
      format: 'porytools-feedback',
      node: 9,
      goal: { node: 9, rows: inHand.rows, horizon: 'thisTurn' },
      goalText: expect.stringMatching(/in hand, this turn$/),
      answer: null,
      error: 'the engine refused a step of the line',
      cardSupport: '1',
    })
    const decoded = decodeStudy(json.study)
    expect('study' in decoded && decoded.study.goals[0].rows).toEqual(inHand.rows)
  })

  it('never shows on "Not available yet"', async () => {
    seed([{ ...inHand, horizon: 'nextTurn' }])
    const sheet = await open()
    expect(sheet).toHaveTextContent('Not available yet')
    expect(within(sheet).queryByRole('button', { name: KNOW })).toBeNull()
  })
})
