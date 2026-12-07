// "Report issue" (docs/solver.md, "Missed lines"): the versioned JSON the player
// sends the owner, checked field by field against the spec's example.
import { describe, expect, it } from 'vitest'
import { feedbackJson, type FeedbackInput } from './feedback.ts'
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
      },
      goalText: 'Solrock and Riolu in hand, this turn',
      answer: { odds: 0.87, line: ['Bench Meowth ex', 'Play Ultra Ball'] },
      outs: ['Riolu', 'Solrock', 'Ultra Ball'],
      notConsidered: [],
      skipped: [],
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
      'cardSupport',
      'feedback',
      'study',
    ])
  })

  it('carries the skipped lines: card, step and reason', () => {
    const skipped = [{ card: 'Ultra Ball', step: 'its discard', reason: 'TooFewPicks' }]
    expect(JSON.parse(feedbackJson({ ...input, skipped })).skipped).toEqual(skipped)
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
