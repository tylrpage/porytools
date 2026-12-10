// A Study: a record, plus later the goals set at its nodes and notes (GLOSSARY.md). Shared as
// a code: versioned JSON compressed with lz-string, like decklists in the URL. A bare game
// record opens as a Study with nothing else.
import LZString from 'lz-string'
import type { GameRecord } from '../game/solver.ts'
import type { Thinning } from '../game/types/Thinning'

/** Where a note sits: a main-line node (the record's node number), or null for the start
 *  (node 0 of a new game). */
export type NoteAt = number | null

/** A player's text on the start or a main-line node; never in the record. */
export interface StudyNote {
  node: NoteAt
  text: string
}

/** One row of a goal's builder: its part, and what the part needs. `key` is a card picker
 *  key; Pokémon are named (`pokemon`), never a card on the board. `energy: null` is any
 *  Energy. */
export type GoalPart =
  | { part: 'inHand'; key: string; atLeast: number }
  | { part: 'inPlay'; key: string; atLeast: number; where: InPlayWhere }
  | { part: 'canAttack'; pokemon: string; attack: string }
  | { part: 'energyAttached'; atLeast: number; energy: string | null; pokemon: string }

/** Where an In play row counts: in play (the Stadium too), Active, or on the Bench. */
export type InPlayWhere = 'inPlay' | 'active' | 'bench'
const WHERE: readonly string[] = ['inPlay', 'active', 'bench']

/** A custom group made in the goal builder, saved with its goal: card ids, as picker keys
 *  name them (`card:<id>`). */
export interface StudyGroup {
  key: string
  name: string
  cards: string[]
}

/** The goal builder's horizon: This turn or Next turn in a turn; By your turn 1 or 2 in the
 *  setup (node 0 of a new game, an import's setup nodes). */
export type GoalHorizon = 'thisTurn' | 'nextTurn' | 'yourTurn1' | 'yourTurn2'

const HORIZONS: readonly GoalHorizon[] = ['thisTurn', 'nextTurn', 'yourTurn1', 'yourTurn2']

/** Whether this version runs a goal: this turn, any of the builder's parts (M6b 12). Any
 *  other goal (Next turn, or from the setup by your turn 1 or 2, owner 2026-12-04) opens and
 *  shows, marked "Not available yet", with no run; a goal of this turn the line rules don't
 *  answer yet says so after its run. */
export function isAvailable(goal: Pick<StudyGoal, 'horizon'>): boolean {
  return goal.horizon === 'thisTurn'
}

/** Going first or second, for a setup goal on a record that doesn't say (node 0). */
export type GoalGoing = 'first' | 'second'

/** A goal set at a node, kept as the builder's rows so Edit reopens it exactly. Never its
 *  results. */
export interface StudyGoal {
  /** Names the goal while the page is open; not saved in the code (numbered on reading). */
  id: number
  node: NoteAt
  /** The builder's rows: every group must hold; within a group, any one part. */
  rows: GoalPart[][]
  horizon: GoalHorizon
  /** A setup goal's going first or second, when the record doesn't say. */
  going?: GoalGoing
  /** The custom groups its rows can name; none when it has none. */
  groups?: StudyGroup[]
  /** How much thinning the analysis tries (docs/solver.md, "The thinning option"); none:
   *  `DEFAULT_THINNING`. */
  thinning?: Thinning
  note?: string
}

const THINNINGS: readonly Thinning[] = ['all', 'noSearches', 'none']

/** The thinning option's default while the owner explores (docs/solver.md). */
export const DEFAULT_THINNING: Thinning = 'noSearches'

/** The level the goal builder starts at (owner, 2026-12-10): a goal is stored with the level
 *  picked, so this never changes what a stored goal runs at. */
export const BUILDER_THINNING: Thinning = 'none'

/** A goal's thinning level. */
export function thinningOf(goal: Pick<StudyGoal, 'thinning'>): Thinning {
  return goal.thinning ?? DEFAULT_THINNING
}

export interface Study {
  record: GameRecord
  notes: StudyNote[]
  goals: StudyGoal[]
}

/** About 500 characters (docs/replay-viewer.md, Goals and notes). */
export const MAX_NOTE = 500

const FORMAT = 'porytools-study'
const VERSION = 1

export type Decoded = { study: Study } | { error: string }

export function encodeStudy(study: Study): string {
  const goals = study.goals.map(({ id: _id, ...goal }) => goal)
  const body = { format: FORMAT, version: VERSION, record: study.record, notes: study.notes, goals }
  return LZString.compressToEncodedURIComponent(JSON.stringify(body))
}

/** Whether the Study holds work that closing it would lose: notes or goals. */
export function studyHasWork(study: Study): boolean {
  return study.notes.length > 0 || study.goals.length > 0
}

const notStudy = (why: string): Decoded => ({ error: `Not a Study: ${why}` })
const NEITHER = "this isn't a Study code or a game record."

export function decodeStudy(text: string): Decoded {
  const code = text.trim()
  if (code === '') return { error: 'Paste a Study first.' }
  const json = code.startsWith('{') ? code : LZString.decompressFromEncodedURIComponent(code)
  if (!json) return notStudy(NEITHER)
  let value: {
    format?: unknown
    version?: unknown
    record?: unknown
    notes?: unknown
    goals?: unknown
  } | null
  try {
    value = JSON.parse(json)
  } catch {
    return notStudy(NEITHER)
  }
  if (value?.format === 'porytools-game')
    return { study: { record: value as GameRecord, notes: [], goals: [] } }
  if (value?.format !== FORMAT) return notStudy(NEITHER)
  if (value.version !== VERSION)
    return { error: 'This Study is from a newer version of porytools and can’t be opened here.' }
  const record = value.record as GameRecord | undefined
  if (record?.format !== 'porytools-game') return notStudy('it holds no game record.')
  const goals = readGoals(value.goals)
  if (goals === null)
    return {
      error:
        'This Study has goals this version of porytools can’t read, so it can’t be opened here.',
    }
  return { study: { record, notes: readNotes(value.notes), goals } }
}

function readPart(value: unknown): GoalPart | null {
  const p = value as Record<string, unknown> | null
  const text = (v: unknown): v is string => typeof v === 'string'
  const count = (v: unknown): v is number => Number.isInteger(v) && (v as number) >= 1
  switch (p?.part) {
    case 'inHand':
      return text(p.key) && count(p.atLeast)
        ? { part: 'inHand', key: p.key, atLeast: p.atLeast }
        : null
    case 'inPlay':
      return text(p.key) && count(p.atLeast) && text(p.where) && WHERE.includes(p.where)
        ? { part: 'inPlay', key: p.key, atLeast: p.atLeast, where: p.where as InPlayWhere }
        : null
    case 'canAttack':
      return text(p.pokemon) && text(p.attack)
        ? { part: 'canAttack', pokemon: p.pokemon, attack: p.attack }
        : null
    case 'energyAttached':
      return count(p.atLeast) && (p.energy === null || text(p.energy)) && text(p.pokemon)
        ? { part: 'energyAttached', atLeast: p.atLeast, energy: p.energy, pokemon: p.pokemon }
        : null
    default:
      return null
  }
}

/** The goals of a code, numbered in order; a code written before goals has none. A goal that
 *  isn't understood whole (a part or horizon from a newer version) makes the code unreadable:
 *  null, never a goal read in part. */
function readGoals(value: unknown): StudyGoal[] | null {
  if (value === undefined) return []
  if (!Array.isArray(value)) return null
  const goals: StudyGoal[] = []
  for (const g of value as Partial<StudyGoal>[]) {
    const at = g?.node
    const horizon = g.horizon
    if (!(typeof at === 'number' || at === null)) return null
    if (horizon === undefined || !HORIZONS.includes(horizon)) return null
    const going = g.going
    if (going !== undefined && going !== 'first' && going !== 'second') return null
    if (!Array.isArray(g.rows) || g.rows.length === 0) return null
    const rows: GoalPart[][] = []
    for (const row of g.rows as unknown[]) {
      if (!Array.isArray(row) || row.length === 0) return null
      const parts = row.map(readPart)
      if (parts.some((p) => p === null)) return null
      rows.push(parts as GoalPart[])
    }
    const goal: StudyGoal = { id: goals.length, node: at, rows, horizon }
    if (going !== undefined) goal.going = going
    if (g.thinning !== undefined) {
      if (!THINNINGS.includes(g.thinning)) return null
      goal.thinning = g.thinning
    }
    if (g.groups !== undefined) {
      const groups = readGroups(g.groups)
      if (groups === null) return null
      goal.groups = groups
    }
    if (typeof g.note === 'string' && g.note !== '') goal.note = g.note.slice(0, MAX_NOTE)
    goals.push(goal)
  }
  return goals
}

function readGroups(value: unknown): StudyGroup[] | null {
  if (!Array.isArray(value)) return null
  const groups: StudyGroup[] = []
  for (const g of value as Partial<StudyGroup>[]) {
    if (typeof g?.key !== 'string' || typeof g.name !== 'string' || !Array.isArray(g.cards))
      return null
    if (!g.cards.every((c) => typeof c === 'string')) return null
    groups.push({ key: g.key, name: g.name, cards: [...g.cards] })
  }
  return groups
}

/** The well-formed notes of a code; a code written before notes has none. */
function readNotes(value: unknown): StudyNote[] {
  if (!Array.isArray(value)) return []
  const notes: StudyNote[] = []
  for (const n of value as Partial<StudyNote>[]) {
    const at = n?.node
    if ((typeof at === 'number' || at === null) && typeof n.text === 'string' && n.text !== '')
      notes.push({ node: at, text: n.text.slice(0, MAX_NOTE) })
  }
  return notes
}
