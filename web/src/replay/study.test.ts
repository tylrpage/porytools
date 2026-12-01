import LZString from 'lz-string'
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import { decodeStudy, encodeStudy, studyHasWork, MAX_NOTE, type Study } from './study.ts'

const record = { format: 'porytools-game', version: 1, nodes: [] } as unknown as GameRecord
const study: Study = { record, notes: [] }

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
      study: { record, notes: [{ node: 1, text: 'x'.repeat(MAX_NOTE) }] },
    })
  })

  it('has work to lose once it has a note', () => {
    expect(studyHasWork(study)).toBe(false)
    expect(studyHasWork({ record, notes: [{ node: 0, text: 'n' }] })).toBe(true)
  })
})
