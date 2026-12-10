import LZString from 'lz-string'
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import {
  decodeStudy,
  encodeStudy,
  studyHasWork,
  MAX_NOTE,
  type Study,
  type StudyGoal,
  thinningOf,
} from './study.ts'

const record = { format: 'porytools-game', version: 1, nodes: [] } as unknown as GameRecord
const study: Study = { record, notes: [], goals: [] }

const goal = (id: number, node: number | null, note?: string): StudyGoal => ({
  id,
  node,
  rows: [[{ part: 'inHand', key: 'card:sv1-1', atLeast: 1 }]],
  horizon: 'thisTurn',
  ...(note === undefined ? {} : { note }),
})
const codeOf = (body: object) =>
  LZString.compressToEncodedURIComponent(
    JSON.stringify({ format: 'porytools-study', version: 1, record, ...body }),
  )

describe('Study code', () => {
  it('decodes what it encoded', () => {
    const code = encodeStudy(study)
    expect(code).not.toContain('porytools-game')
    expect(decodeStudy(code)).toEqual({ study })
    expect(decodeStudy(`  ${code}\n`)).toEqual({ study })
  })

  it('opens a bare record as a Study with nothing else', () => {
    expect(decodeStudy(JSON.stringify(record, null, 2))).toEqual({ study })
  })

  it('refuses a version it does not know, without reading any of it', () => {
    const future = LZString.compressToEncodedURIComponent(
      JSON.stringify({ format: 'porytools-study', version: 99, record, goals: [{ new: 'shape' }] }),
    )
    expect(decodeStudy(future)).toEqual({ error: expect.stringMatching(/newer version/) })
  })

  it('refuses text that is not a Study or a record', () => {
    expect(decodeStudy('')).toEqual({ error: expect.any(String) })
    expect(decodeStudy('hello there')).toEqual({ error: expect.stringMatching(/Not a Study/) })
    expect(decodeStudy('{"a":1}')).toEqual({ error: expect.stringMatching(/Not a Study/) })
  })

  it('carries notes, and opens a version 1 code written before notes', () => {
    const noted: Study = {
      record,
      notes: [
        { node: null, text: 'Going second' },
        { node: 3, text: 'Should have kept the Switch' },
      ],
      goals: [],
    }
    expect(decodeStudy(encodeStudy(noted))).toEqual({ study: noted })
    const before = LZString.compressToEncodedURIComponent(
      JSON.stringify({ format: 'porytools-study', version: 1, record }),
    )
    expect(decodeStudy(before)).toEqual({ study })
  })

  it('keeps only well-formed notes, within the limit', () => {
    const code = LZString.compressToEncodedURIComponent(
      JSON.stringify({
        format: 'porytools-study',
        version: 1,
        record,
        notes: [
          { node: 1, text: 'x'.repeat(MAX_NOTE + 50) },
          { node: 'a', text: 'bad' },
          { text: 'nowhere' },
          7,
        ],
      }),
    )
    expect(decodeStudy(code)).toEqual({
      study: { record, notes: [{ node: 1, text: 'x'.repeat(MAX_NOTE) }], goals: [] },
    })
  })

  it('has work to lose once it has a note', () => {
    expect(studyHasWork(study)).toBe(false)
    expect(studyHasWork({ record, notes: [{ node: 0, text: 'n' }], goals: [] })).toBe(true)
  })

  it('has work to lose once it has a goal', () => {
    expect(studyHasWork({ record, notes: [], goals: [goal(0, 4)] })).toBe(true)
  })

  it('carries goals: their rows, horizon, node and note, in order', () => {
    const goals: StudyGoal[] = [
      goal(0, null),
      {
        id: 1,
        node: 7,
        rows: [
          [
            { part: 'inHand', key: 'card:a', atLeast: 2 },
            { part: 'inHand', key: 'card:b', atLeast: 1 },
          ],
          [{ part: 'inHand', key: 'card:c', atLeast: 1 }],
        ],
        horizon: 'thisTurn',
        note: 'Needs the Ball',
      },
    ]
    const withGoals: Study = { record, notes: [], goals }
    expect(decodeStudy(encodeStudy(withGoals))).toEqual({ study: withGoals })
  })

  it('carries a goal by next turn', () => {
    const goals: StudyGoal[] = [{ ...goal(0, 4), horizon: 'nextTurn' }]
    const withGoals: Study = { record, notes: [], goals }
    expect(decodeStudy(encodeStudy(withGoals))).toEqual({ study: withGoals })
  })

  it('carries setup goals: by your turn 1 or 2, going first or second', () => {
    const goals: StudyGoal[] = [
      { ...goal(0, null), horizon: 'yourTurn1', going: 'first' },
      { ...goal(1, null), horizon: 'yourTurn2', going: 'second' },
      { ...goal(2, 3), horizon: 'yourTurn2' },
    ]
    const withGoals: Study = { record, notes: [], goals }
    expect(decodeStudy(encodeStudy(withGoals))).toEqual({ study: withGoals })
  })

  it("carries a goal's thinning level, and a goal without one reads as the default", () => {
    const goals: StudyGoal[] = [
      { ...goal(0, 4), thinning: 'all' },
      { ...goal(1, 4), thinning: 'none' },
      goal(2, 4),
    ]
    const withGoals: Study = { record, notes: [], goals }
    expect(decodeStudy(encodeStudy(withGoals))).toEqual({ study: withGoals })
    expect(goals.map(thinningOf)).toEqual(['all', 'none', 'noSearches'])
  })

  it('carries Can attack and Energy attached rows, Pokémon by name', () => {
    const goals: StudyGoal[] = [
      {
        id: 0,
        node: 3,
        rows: [
          [{ part: 'canAttack', pokemon: 'Dragapult ex', attack: 'Phantom Dive' }],
          [
            { part: 'energyAttached', atLeast: 2, energy: 'Fire', pokemon: 'Dragapult ex' },
            { part: 'energyAttached', atLeast: 1, energy: null, pokemon: 'Drakloak' },
          ],
        ],
        horizon: 'thisTurn',
      },
    ]
    const withGoals: Study = { record, notes: [], goals }
    expect(decodeStudy(encodeStudy(withGoals))).toEqual({ study: withGoals })
  })

  it('carries In play rows and the custom groups saved with the goal', () => {
    const goals: StudyGoal[] = [
      {
        id: 0,
        node: 3,
        rows: [
          [{ part: 'inPlay', key: 'custom-1', atLeast: 2, where: 'bench' }],
          [{ part: 'inPlay', key: 'card:sv1-9', atLeast: 1, where: 'inPlay' }],
        ],
        horizon: 'thisTurn',
        groups: [{ key: 'custom-1', name: 'Attackers', cards: ['sv1-1', 'sv1-2'] }],
      },
    ]
    const withGoals: Study = { record, notes: [], goals }
    expect(decodeStudy(encodeStudy(withGoals))).toEqual({ study: withGoals })
  })

  it('refuses In play rows and groups it cannot read whole', () => {
    const row = (part: object) => ({ node: 1, rows: [[part]], horizon: 'thisTurn' })
    const inPlay = { part: 'inPlay', key: 'card:a', atLeast: 1, where: 'inPlay' }
    const bad = [
      row({ ...inPlay, where: 'discard' }),
      row({ ...inPlay, atLeast: 0 }),
      row({ ...inPlay, key: undefined }),
      { ...row(inPlay), groups: [{ key: 'custom-1', name: 'G' }] },
      { ...row(inPlay), groups: [{ key: 'custom-1', name: 'G', cards: [3] }] },
      { ...row(inPlay), groups: 'none' },
    ]
    for (const g of bad)
      expect(decodeStudy(codeOf({ goals: [g] }))).toEqual({ error: expect.stringMatching(/goals/) })
  })

  it('refuses Can attack and Energy attached rows that are missing what they need', () => {
    const bad = [
      { part: 'canAttack', pokemon: 'Dragapult ex' },
      { part: 'canAttack', pokemon: 3, attack: 'Phantom Dive' },
      { part: 'energyAttached', atLeast: 0, energy: null, pokemon: 'Dreepy' },
      { part: 'energyAttached', atLeast: 1, energy: 7, pokemon: 'Dreepy' },
      { part: 'energyAttached', atLeast: 1, energy: 'Fire' },
    ]
    for (const part of bad)
      expect(
        decodeStudy(codeOf({ goals: [{ node: 1, rows: [[part]], horizon: 'thisTurn' }] })),
      ).toEqual({ error: expect.stringMatching(/goals/) })
  })

  it('numbers the goals it reads, and never saves those numbers', () => {
    const code = encodeStudy({ record, notes: [], goals: [goal(5, 1), goal(9, 2)] })
    const decoded = decodeStudy(code)
    expect('study' in decoded && decoded.study.goals.map((g) => g.id)).toEqual([0, 1])
    expect(
      JSON.parse(LZString.decompressFromEncodedURIComponent(code)).goals[0],
    ).not.toHaveProperty('id')
  })

  it('refuses a Study whose goals it cannot read whole, rather than half-reading them', () => {
    const unknownPart = { node: 1, rows: [[{ part: 'knockOut', name: 'X' }]], horizon: 'thisTurn' }
    const unknownHorizon = { ...goal(0, 1), horizon: 'turn3' }
    const noRows = { node: 1, horizon: 'thisTurn' }
    const oddGoing = { ...goal(0, null), horizon: 'yourTurn1', going: 'third' }
    const oddThinning = { ...goal(0, 1), thinning: 'some' }
    for (const bad of [unknownPart, unknownHorizon, noRows, oddGoing, oddThinning])
      expect(decodeStudy(codeOf({ goals: [goal(0, 1), bad] }))).toEqual({
        error: expect.stringMatching(/goals/),
      })
  })

  it('keeps a goal note within the limit and drops an empty one', () => {
    const decoded = decodeStudy(
      codeOf({
        goals: [
          { ...goal(0, 1), note: 'y'.repeat(MAX_NOTE + 9) },
          { ...goal(1, 2), note: '' },
        ],
      }),
    )
    expect('study' in decoded && decoded.study.goals.map((g) => g.note)).toEqual([
      'y'.repeat(MAX_NOTE),
      undefined,
    ])
  })
})
