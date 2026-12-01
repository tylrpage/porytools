import { describe, expect, it } from 'vitest'
import { migrate, type Session } from './session.ts'

const old = (fields: object) =>
  ({ kind: 'import', log: 'L', deck: 'D', answers: [], at: 2, ...fields }) as unknown as Session

describe('migrate', () => {
  it('opens an old save on the prize question (then first) at the first question', () => {
    expect(migrate(old({ prizes: ['MEG-130'], onPrizes: true, done: false }))).toEqual({
      kind: 'import',
      log: 'L',
      deck: 'D',
      prizes: ['MEG-130'],
      played: [],
      answers: [],
      stage: 'questions',
      at: 0,
    })
  })

  it('keeps an old save where it was, or finished', () => {
    expect(migrate(old({ onPrizes: false, done: false }))).toMatchObject({
      stage: 'questions',
      at: 2,
      prizes: [],
    })
    expect(migrate(old({ done: true }))).toMatchObject({ stage: 'done' })
    expect(migrate(old({}))).not.toHaveProperty('done')
  })

  it('opens a record saved before Studies as a Study', () => {
    const record = { format: 'porytools-game', version: 1, nodes: [] }
    const saved = { kind: 'record', json: JSON.stringify(record) } as unknown as Session
    expect(migrate(saved)).toEqual({ kind: 'study', study: { record, notes: [], goals: [] } })
  })

  it('gives a Study saved before notes an empty list', () => {
    const record = { format: 'porytools-game', version: 1, nodes: [] }
    const saved = { kind: 'study', study: { record } } as unknown as Session
    expect(migrate(saved)).toEqual({ kind: 'study', study: { record, notes: [], goals: [] } })
  })
})
