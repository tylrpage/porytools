import { describe, expect, it } from 'vitest'
import { focusOf } from './replay'
import type { State } from './solver'
import type { Action } from './types/Action'

// Just the fields focusOf reads: card 1 in hand, card 2 in the discard.
const table = (hand: number[], discard: number[], deck: number[] = []) =>
  ({
    stadium: [],
    cards: { 1: { owner: 0, card: 'MEG-131' }, 2: { owner: 0, card: 'SVI-187' } },
    players: [
      {
        hand,
        discard,
        deck: { top: deck, bottom: [] },
        prizes: [],
        lostZone: [],
        pending: [],
        active: null,
        bench: [],
      },
    ],
  }) as unknown as State

describe('focusOf', () => {
  it("doesn't show a search's look at the whole deck", () => {
    const action = {
      type: 'playTrainer',
      player: 0,
      card: 1,
      changes: [{ type: 'lookAtDeck', player: 0, contents: [['SVI-187', 4]] }],
    } as unknown as Action
    expect(focusOf(action, table([1], []), table([], [1])).seen).toEqual([])
  })

  it('shows a known card put into the deck, which the board can’t highlight there', () => {
    const action = {
      type: 'playTrainer',
      player: 0,
      card: 1,
      changes: [{ type: 'toDeck', cards: [2], pos: 'top' }],
    } as unknown as Action
    const seen = focusOf(action, table([1], [2]), table([], [1], [2])).seen
    expect(seen).toEqual([{ id: 2, print: 'SVI-187', count: 1 }])
  })
  it("doesn't show a hand shuffled into the deck (Judge): the previous action showed it", () => {
    const action = {
      type: 'playTrainer',
      player: 0,
      card: 1,
      changes: [{ type: 'toDeck', cards: [2], pos: 'top' }],
    } as unknown as Action
    expect(focusOf(action, table([1, 2], []), table([], [1], [2])).seen).toEqual([])
  })
})
