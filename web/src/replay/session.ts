// What /replay has open: a pasted record, or a Live log import (in progress or finished).
// Saved in this browser after every change and reopened on the next visit
// (docs/live-import.md, Sessions). Only one is kept for now.
import type { Answer } from '../game/types/Answer'

export type Session =
  | { kind: 'record'; json: string }
  | {
      kind: 'import'
      log: string
      /** Your decklist as typed. */
      deck: string
      /** Your prizes as filled in, besides the ones the log shows you taking. */
      prizes: string[]
      /** The prize question is shown (it comes before the others). */
      onPrizes: boolean
      /** One per question, in the order asked. */
      answers: Answer[]
      /** The question shown: answers before it are fixed for the importer. */
      at: number
      /** Every question answered: the record opens in the normal viewer. */
      done: boolean
    }

// Storage can be unavailable (private mode, blocked site data): then nothing is kept.
const STORAGE_KEY = 'porytools.replay.session'

export function loadSession(): Session | null {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (!saved) return null
    const session = JSON.parse(saved) as Session
    // Saved before the prize question existed.
    if (session.kind === 'import') {
      session.prizes ??= []
      session.onPrizes ??= false
    }
    return session
  } catch {
    return null
  }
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
