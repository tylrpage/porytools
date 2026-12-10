// "Report issue" (docs/solver.md, "Missed lines"): the versioned JSON a player copies
// and sends the owner. A database can store it as-is later.
import type { Skip } from '../game/types/Skip.ts'
import type { SolverReport } from '../game/types/SolverReport.ts'
import { thinningOf, type StudyGoal } from './study.ts'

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
  /** The solver section (docs/solver.md, "The report's solver section"): an answer's draws,
   *  each group and its source; an error's harmless stack and NotExact. None: too big. */
  solver?: SolverReport
  /** The card-support data version. */
  cardSupport: string
  /** The player's text. */
  text: string
  /** The Study code, so the owner can open the game. */
  study: string
}

/** The most draws, and groups a draw, a report carries: a big answer's full section runs to
 *  megabytes (thousands of groups), too much to paste. `solver/tests/report.rs` prints it all. */
export const REPORT_DRAWS = 40
export const REPORT_GROUPS = 20

/** The solver section as a report carries it: the first `REPORT_DRAWS` draws in the tree's
 *  order, each with its `REPORT_GROUPS` likeliest groups (in the order built), and how many of
 *  each were left out. */
export function reportedSolver(solver: SolverReport): ReportedSolver {
  const draws = solver.draws.slice(0, REPORT_DRAWS).map((draw) => {
    if (draw.groups.length <= REPORT_GROUPS) return draw
    const kept = new Set(
      [...draw.groups].sort((a, b) => b.chance - a.chance).slice(0, REPORT_GROUPS),
    )
    const left = draw.groups.filter((g) => !kept.has(g))
    return {
      ...draw,
      groups: draw.groups.filter((g) => kept.has(g)),
      groupsLeft: {
        count: left.length,
        chance: left.reduce((sum, g) => sum + g.chance, 0),
      },
    }
  })
  const drawsLeft = solver.draws.length - draws.length
  return { ...solver, draws, ...(drawsLeft > 0 && { drawsLeft }) }
}

/** A solver section trimmed for a report (`reportedSolver`). */
export type ReportedSolver = Omit<SolverReport, 'draws'> & {
  draws: (SolverReport['draws'][number] & { groupsLeft?: { count: number; chance: number } })[]
  /** Draws past `REPORT_DRAWS`, left out. */
  drawsLeft?: number
}

/** The feedback as JSON text. The goal is kept as the Study stores it, without its id (a
 *  page-local number) and its note (the player's, not about the line), and with its thinning
 *  level always written: the run was made at it. */
export function feedbackJson(input: FeedbackInput): string {
  const { id: _id, note: _note, ...stored } = input.goal
  const goal = { ...stored, thinning: thinningOf(stored) }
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
      ...(input.solver !== undefined && { solver: reportedSolver(input.solver) }),
      cardSupport: input.cardSupport,
      feedback: input.text,
      study: input.study,
    },
    null,
    2,
  )
}
