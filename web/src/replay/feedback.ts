// "Report issue" (docs/solver.md, "Missed lines"): the versioned JSON a player copies
// and sends the owner. A database can store it as-is later.
import type { Skip } from '../game/types/Skip.ts'
import type { StudyGoal } from './study.ts'

/** What the JSON is written from. */
export interface FeedbackInput {
  /** The node analysed (null: the start of a new game). */
  node: number | null
  /** The player's turn as the UI says it ("Your turn 4"). */
  turn: string
  goal: StudyGoal
  /** The goal and its horizon in words. */
  goalText: string
  /** The answer's odds and line as log sentences; null for "Too big for now". */
  answer: { odds: number; line: string[] } | null
  /** The run's error message, when it failed ("Copy error"). */
  error?: string
  /** The outs by card name. */
  outs: string[]
  /** Cards with a card file whose effect no line rule classifies (ticket 03 fills it). */
  notConsidered: string[]
  /** Lines dropped because a step was refused (ADR 0007): card, step and reason. */
  skipped: Skip[]
  /** The card-support data version. */
  cardSupport: string
  /** The player's text. */
  text: string
  /** The Study code, so the owner can open the game. */
  study: string
}

/** The feedback as JSON text. The goal is kept as the Study stores it, without its id (a
 *  page-local number) and its note (the player's, not about the line). */
export function feedbackJson(input: FeedbackInput): string {
  const { id: _id, note: _note, ...goal } = input.goal
  return JSON.stringify(
    {
      format: 'porytools-feedback',
      version: 1,
      node: input.node,
      turn: input.turn,
      goal,
      goalText: input.goalText,
      answer: input.answer,
      ...(input.error !== undefined && { error: input.error }),
      outs: input.outs,
      notConsidered: input.notConsidered,
      skipped: input.skipped,
      cardSupport: input.cardSupport,
      feedback: input.text,
      study: input.study,
    },
    null,
    2,
  )
}
