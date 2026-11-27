import { describe, expect, it } from 'vitest'
import { fixtureDb } from '../cards/fixture.ts'
import type { State } from '../game/solver.ts'
import { sortPrizeOptions } from './prizeOrder.ts'

const db = fixtureDb()

/** An end state that knows only these cards of yours (and one of the opponent's). */
const endKnowing = (...prints: string[]) =>
  ({
    cards: Object.fromEntries([
      ...prints.map((card, i) => [i, { owner: 0, card }]),
      [999, { owner: 1, card: 'MEG-114' }],
    ]),
  }) as unknown as State

describe('sortPrizeOptions', () => {
  it('puts the cards with the most unseen copies first, ties in the odds order', () => {
    const decklist: [string, number][] = [
      ['SVE-2', 10],
      ['MEG-131', 4],
      ['MEG-114', 4],
      ['MEG-50', 3],
    ]
    const end = endKnowing(...Array<string>(3).fill('MEG-131'), ...Array<string>(9).fill('SVE-2'))
    const options: [string, number][] = decklist.map(([print]) => [print, 1])
    const sorted = sortPrizeOptions(options, decklist, end, db).map(([print]) => print)
    // Boss's Orders 4 unseen, Pikachu 3; Ultra Ball and Fire Energy 1 each: Trainer first.
    expect(sorted).toEqual(['MEG-114', 'MEG-50', 'MEG-131', 'SVE-2'])
  })
})
