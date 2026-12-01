// Notes and goals follow their action when a finished import's answers change and the record
// is rebuilt (docs/replay-viewer.md, Goals and notes). Records here are bare action lists.
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import { anchorsOf, moveToRebuilt, type Anchor } from './reanchor.ts'

type A = Record<string, unknown>
const turn = (player: number): A => ({ type: 'startTurn', player, changes: [] })
const play = (card: number): A => ({
  type: 'playCard',
  player: 0,
  card,
  changes: [{ type: 'reveal', cards: { [card]: `P-${card}` }, to: 'all' }],
})
const end: A = { type: 'endTurn', player: 0, changes: [] }
const reveal: A = { type: 'revealStart', changes: [] }
const recordOf = (...actions: A[]) =>
  ({ nodes: actions.map((action) => ({ action })) }) as unknown as GameRecord

// Setup (turn 0): node 0. Turn 1: nodes 1-4. Turn 2: nodes 5-6.
const old = recordOf(reveal, turn(0), play(10), play(11), end, turn(1), play(20))

const note = (node: number | null, text = 'n') => ({ node, text })
const anchored = (nodes: (number | null)[]): (Anchor | null)[] => {
  const at = anchorsOf(old)
  return nodes.map((n) => (n === null ? null : at[n]))
}

describe('moving notes to a rebuilt record', () => {
  it('keeps a note on its action when earlier turns grew', () => {
    const rebuilt = recordOf(
      reveal,
      { type: 'mulligan', player: 0, changes: [] },
      turn(0),
      play(10),
      play(11),
      end,
      turn(1),
      play(20),
    )
    const out = moveToRebuilt([note(3), note(6), note(null)], anchored([3, 6, null]), rebuilt)
    expect(out.moved.map((n) => n.node)).toEqual([4, 7, null])
    expect(out.lost).toEqual([])
  })

  it('moves a note when actions are added before it in its turn', () => {
    const rebuilt = recordOf(reveal, turn(0), play(9), play(10), play(11), end)
    // Same turn, same action (play 11), one place later.
    const out = moveToRebuilt([note(3)], anchored([3]), rebuilt)
    expect(out.moved.map((n) => n.node)).toEqual([4])
  })

  it('keeps each of two identical actions apart', () => {
    const twice = recordOf(turn(0), play(5), play(5), end)
    const at = anchorsOf(twice)
    const out = moveToRebuilt([note(2)], [at[2]], recordOf(turn(0), play(5), play(5), end))
    expect(out.moved.map((n) => n.node)).toEqual([2])
  })

  it('loses a note whose action is gone, or is now in another turn', () => {
    const rebuilt = recordOf(reveal, turn(0), play(10), end, turn(1))
    const out = moveToRebuilt(
      [note(3, 'gone'), note(2, 'kept'), note(6, 'other turn')],
      anchored([3, 2, 6]),
      rebuilt,
    )
    expect(out.moved.map((n) => n.text)).toEqual(['kept'])
    expect(out.lost.map((n) => n.text)).toEqual(['gone', 'other turn'])
  })

  it('goes by what the action was, not what it changed', () => {
    const rebuilt = recordOf(reveal, turn(0), {
      ...play(10),
      changes: [...(play(10).changes as unknown[]), { type: 'other' }],
    })
    const out = moveToRebuilt([note(2)], anchored([2]), rebuilt)
    expect(out.moved.map((n) => n.node)).toEqual([2])
  })

  it('follows an action whose card ids were renumbered, by its print', () => {
    const drew = (id: number, card: string): A => ({
      type: 'startTurn',
      player: 0,
      changes: [{ type: 'draw', player: 0, cards: [{ id, card }] }],
    })
    const bare = (card: number): A => ({ type: 'playCard', player: 0, card, changes: [] })
    const before = recordOf(reveal, drew(30, 'MEG-77'), bare(30), bare(31), end)
    const after = recordOf(reveal, drew(44, 'MEG-77'), bare(44), bare(45), end)
    const at = anchorsOf(before)
    const out = moveToRebuilt([note(2)], [at[2]], after)
    expect(out.moved.map((n) => n.node)).toEqual([2])
    expect(out.lost).toEqual([])
  })
})
