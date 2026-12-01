import { describe, expect, it } from 'vitest'
import type { Card } from '../cards/types.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { resolveStored } from './goals.ts'

const stadium = {
  kind: 'trainer',
  trainer: 'Stadium',
  id: 'MEG-127',
  name: 'Risky Ruins',
  mark: 'I',
  prints: ['MEG-127'],
  tags: [],
  rules: [],
} as Card
const abra = {
  kind: 'pokemon',
  id: 'MEG-54',
  name: 'Abra',
  stage: 'Basic',
  attacks: [],
  abilities: [],
  mark: 'I',
  prints: ['MEG-54'],
} as unknown as Card
const entries: DeckEntry[] = [
  { card: abra, count: 4 },
  { card: stadium, count: 2 },
]

describe('In play rows', () => {
  it('count a Stadium in play only, never Active or on the Bench', () => {
    const [[p]] = resolveStored(entries, [
      [{ part: 'inPlay', key: 'card:MEG-127', atLeast: 1, where: 'active' }],
    ])
    expect(p).toMatchObject({ part: 'inPlay', where: 'inPlay' })
    const [[q]] = resolveStored(entries, [
      [{ part: 'inPlay', key: 'card:MEG-54', atLeast: 1, where: 'bench' }],
    ])
    expect(q).toMatchObject({ part: 'inPlay', where: 'bench' })
  })

  it('name a custom group saved with the goal, over the cards the player has', () => {
    const [[p]] = resolveStored(
      entries,
      [[{ part: 'inPlay', key: 'custom-1', atLeast: 2, where: 'inPlay' }]],
      [{ key: 'custom-1', name: 'Mine', cards: ['MEG-54', 'NOT-1'] }],
    )
    expect(p.part === 'inPlay' && [p.option.label, [...p.option.ids], p.atLeast]).toEqual([
      'Mine',
      ['MEG-54'],
      2,
    ])
  })
})
