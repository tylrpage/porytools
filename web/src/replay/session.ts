// What /replay has open: a Study (a pasted record or Study code), or a Live log import (in
// progress; finished, it is a Study too).
// Saved in this browser after every change and reopened on the next visit
// (docs/live-import.md, Sessions). Only one is kept for now.
import type { Answer } from '../game/types/Answer'
import type { PlayedPrints } from '../game/types/PlayedPrints'
import type { GameRecord } from '../game/solver.ts'
import type { Anchor } from './reanchor.ts'
import type { Study, StudyGoal, StudyNote } from './study.ts'

export type Session =
  | { kind: 'study'; study: Study }
  | {
      kind: 'import'
      log: string
      /** Your decklist as typed. */
      deck: string
      /** Your prizes as filled in: ones you didn't take. */
      prizes: string[]
      /** One per opponent's prints question, in the order asked. */
      played: PlayedPrints[]
      /** One per card question, in the order asked. */
      answers: Answer[]
      /** Where the import is: the opponent's prints questions, the card questions, the prize
       *  question (last), or done (the record opens in the normal viewer). */
      stage: ImportStage
      /** The Study's notes, once the import is done. */
      notes?: StudyNote[]
      /** The Study's goals, once the import is done. */
      goals?: StudyGoal[]
      /** Set by Change answers: where each note and goal (in the same order) sat in the
       *  record then, so finishing moves them to the same actions of the rebuilt record. */
      anchors?: { notes: (Anchor | null)[]; goals: (Anchor | null)[] }
      /** What finishing was last warned would be deleted: finishing again with the same
       *  loss goes ahead. */
      held?: { notes: string[]; goals: string[] }
      /** The prints or card question shown: answers before it are fixed for the importer. */
      at: number
    }

export type ImportStage = 'prints' | 'questions' | 'prizes' | 'done'

/** An import session as saved before the stages: the prize question came first. */
interface OldImport {
  onPrizes?: boolean
  done?: boolean
}

// Storage can be unavailable (private mode, blocked site data): then nothing is kept.
const STORAGE_KEY = 'porytools.replay.session'

export function loadSession(): Session | null {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (!saved) return null
    return migrate(JSON.parse(saved) as Session)
  } catch {
    return null
  }
}

/** Fills in what older saves lack: prizes (before the prize question), the prints
 *  answers, and the stage (old saves had `onPrizes` and `done`; the prize question came
 *  first, so one shown there goes to the first question now). */
export function migrate(session: Session): Session {
  // Before Studies, a record was kept as its JSON text.
  const saved = session as Session | { kind: 'record'; json: string }
  if (saved.kind === 'record')
    return {
      kind: 'study',
      study: { record: JSON.parse(saved.json) as GameRecord, notes: [], goals: [] },
    }
  if (session.kind === 'study') {
    // Saved before notes, before goals.
    session.study.notes ??= []
    session.study.goals ??= []
    return session
  }
  const old = session as Session & OldImport
  session.prizes ??= []
  session.played ??= []
  if (!session.stage) {
    session.stage = old.done ? 'done' : 'questions'
    if (old.onPrizes) session.at = 0
  }
  delete old.onPrizes
  delete old.done
  return session
}

export function saveSession(session: Session | null) {
  try {
    if (session) localStorage.setItem(STORAGE_KEY, JSON.stringify(session))
    else localStorage.removeItem(STORAGE_KEY)
  } catch {
    // Not saved; the session still works for this visit.
  }
}

/** The log with both usernames replaced (You → "Player", the opponent → "Opponent"). */
export function anonymizeLog(log: string): string {
  const lines = log.split(/\r?\n/)
  const names: [string, string][] = []
  lines.forEach((line, i) => {
    const m = /^(.+) drew 7 cards for the opening hand\.$/.exec(line.trim())
    if (!m) return
    // Your opening hand is listed ("• …" two lines on); the opponent's isn't.
    const yours = lines[i + 2]?.trim().startsWith('•') ?? false
    names.push([m[1], yours ? 'Player' : 'Opponent'])
  })
  // Longest first, so a name inside the other one isn't replaced half-way.
  names.sort((a, b) => b[0].length - a[0].length)
  return names.reduce((text, [name, as]) => text.split(name).join(as), log)
}
