import LZString from 'lz-string'
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import { decodeStudy, encodeStudy, type Study } from './study.ts'

const record = { format: 'porytools-game', version: 1, nodes: [] } as unknown as GameRecord
const study: Study = { record }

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
})
