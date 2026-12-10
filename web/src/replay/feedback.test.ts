// "Report issue" (docs/solver.md, "Missed lines"): the versioned JSON the player
// sends the owner, checked field by field against the spec's example.
import { describe, expect, it } from 'vitest'
import {
  feedbackJson,
  REPORT_DRAWS,
  REPORT_GROUPS,
  reportedSolver,
  type FeedbackInput,
} from './feedback.ts'
import type { SolverReport } from '../game/types/SolverReport.ts'
import type { StudyGoal } from './study.ts'

const goal: StudyGoal = {
  id: 3,
  node: 44,
  rows: [
    [{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }],
    [{ part: 'inHand', key: 'card:MEG-76', atLeast: 1 }],
  ],
  horizon: 'thisTurn',
  note: 'my note',
}

const input: FeedbackInput = {
  node: 44,
  turn: 'Your turn 4',
  goal,
  goalText: 'Solrock and Riolu in hand, this turn',
  answer: { odds: 0.87, line: ['Bench Meowth ex', 'Play Ultra Ball'] },
  outs: ['Riolu', 'Solrock', 'Ultra Ball'],
  notConsidered: [],
  skipped: [],
  solver: { draws: [], harmless: [] },
  cardSupport: '1',
  text: 'I would play Poké Pad first',
  study: 'CODE',
}

describe('the feedback JSON', () => {
  it('has the spec fields, in order', () => {
    expect(JSON.parse(feedbackJson(input))).toEqual({
      format: 'porytools-feedback',
      version: 1,
      node: 44,
      turn: 'Your turn 4',
      goal: {
        node: 44,
        rows: goal.rows,
        horizon: 'thisTurn',
        // Always written, the default for a goal stored without one: the level it ran at.
        thinning: 'noSearches',
      },
      goalText: 'Solrock and Riolu in hand, this turn',
      answer: { odds: 0.87, line: ['Bench Meowth ex', 'Play Ultra Ball'] },
      outs: ['Riolu', 'Solrock', 'Ultra Ball'],
      notConsidered: [],
      skipped: [],
      solver: { draws: [], harmless: [] },
      cardSupport: '1',
      feedback: 'I would play Poké Pad first',
      study: 'CODE',
    })
    expect(Object.keys(JSON.parse(feedbackJson(input)))).toEqual([
      'format',
      'version',
      'node',
      'turn',
      'goal',
      'goalText',
      'answer',
      'outs',
      'notConsidered',
      'skipped',
      'solver',
      'cardSupport',
      'feedback',
      'study',
    ])
  })

  it('carries the skipped lines: card, step and reason', () => {
    const skipped = [{ card: 'Ultra Ball', step: 'its discard', reason: 'TooFewPicks' }]
    expect(JSON.parse(feedbackJson({ ...input, skipped })).skipped).toEqual(skipped)
  })

  it("carries the solver section: each draw's groups and their sources", () => {
    const solver: SolverReport = {
      draws: [
        {
          line: ["play Lillie's Determination"],
          card: "Lillie's Determination",
          kind: 'draw',
          harmless: ['MEE-5'],
          stack: [],
          groups: [
            {
              cards: [{ count: 1, prints: ['MEG-76'] }],
              chance: 0.3,
              odds: 1,
              example: { kind: 'cards', value: ['MEG-76', 'MEE-5'] },
              source: { by: 'line', rules: ['goalHolds'] },
            },
          ],
        },
      ],
      harmless: [],
    }
    expect(JSON.parse(feedbackJson({ ...input, solver })).solver).toEqual(solver)
  })

  it("an error's solver section has the harmless stack and NotExact's card and draw", () => {
    const solver: SolverReport = {
      draws: [],
      harmless: [['MEE-5', 'TEST-2']],
      notExact: { card: 'Basic Psychic Energy', draw: 'Energy Draw 2 Pokémon' },
    }
    const json = JSON.parse(feedbackJson({ ...input, answer: null, error: 'NotExact', solver }))
    expect(json.solver).toEqual(solver)
  })

  it('keeps the likeliest groups of a big draw and the first draws, and counts the rest', () => {
    const group = (chance: number) => ({
      cards: [],
      chance,
      odds: 0,
      example: { kind: 'cards' as const, value: [] },
      source: { by: 'ceiling' as const },
    })
    // 25 groups: the 5 least likely (chance 0.001 each) are left out.
    const groups = [
      ...Array.from({ length: 5 }, () => group(0.001)),
      ...Array.from({ length: 20 }, () => group(0.04975)),
    ]
    const draw = { line: [], card: 'Judge', kind: 'draw' as const, harmless: [], stack: [], groups }
    const solver: SolverReport = {
      draws: Array.from({ length: REPORT_DRAWS + 2 }, () => draw),
      harmless: [],
    }
    const reported = reportedSolver(solver)
    expect(reported.draws).toHaveLength(REPORT_DRAWS)
    expect(reported.drawsLeft).toBe(2)
    expect(reported.draws[0].groups).toHaveLength(REPORT_GROUPS)
    expect(reported.draws[0].groups.every((g) => g.chance === 0.04975)).toBe(true)
    expect(reported.draws[0].groupsLeft?.count).toBe(5)
    expect(reported.draws[0].groupsLeft?.chance).toBeCloseTo(0.005)
    // A small section is carried as it is.
    const small: SolverReport = { draws: [{ ...draw, groups: groups.slice(0, 3) }], harmless: [] }
    expect(reportedSolver(small)).toEqual(small)
  })

  it('has no solver section when the run gave none (too big)', () => {
    const json = JSON.parse(feedbackJson({ ...input, answer: null, solver: undefined }))
    expect(json).not.toHaveProperty('solver')
  })

  it('stores the goal as the Study does: no id, no note, the node kept', () => {
    const { goal: stored } = JSON.parse(feedbackJson(input))
    expect(stored).not.toHaveProperty('id')
    expect(stored).not.toHaveProperty('note')
  })

  it('keeps groups and going when the goal has them', () => {
    const groups = [{ key: 'g1', name: 'Gongs', cards: ['card:A-1'] }]
    const { goal: stored } = JSON.parse(
      feedbackJson({ ...input, goal: { ...goal, going: 'second', groups } }),
    )
    expect(stored.going).toBe('second')
    expect(stored.groups).toEqual(groups)
  })

  it('has no answer when the goal is too big for now', () => {
    const json = JSON.parse(feedbackJson({ ...input, answer: null }))
    expect(json.answer).toBeNull()
    expect(json.goalText).toBe('Solrock and Riolu in hand, this turn')
  })

  it('has the error after the answer when the run failed', () => {
    const json = JSON.parse(feedbackJson({ ...input, answer: null, text: '', error: 'refused' }))
    expect(json.error).toBe('refused')
    expect(Object.keys(json).slice(6, 8)).toEqual(['answer', 'error'])
  })

  it('has a null node at the start of a new game', () => {
    expect(JSON.parse(feedbackJson({ ...input, node: null, turn: 'Setup' })).node).toBeNull()
  })
})
