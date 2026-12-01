// Notes and goals are keyed by record node. When a finished import's answers change and the
// record is rebuilt, each one follows its action: the same turn, the same action (its
// content, and its position among that turn's actions), not the raw node number.
import { lineThrough } from '../game/replay.ts'
import type { GameRecord } from '../game/solver.ts'
import type { NoteAt } from './study.ts'

/** An action of the main line, named so it can be found in a rebuilt record. */
export interface Anchor {
  /** Global turn number the action belongs to (0: setup). */
  turn: number
  /** The action's content without its changes (what it did to the cards). */
  sig: string
  /** Its position among that turn's actions. */
  nth: number
  /** Which of that turn's identical actions it is (the first, the second...). */
  same: number
}

/** Each main-line node's anchor, by node number. */
/** The prints the record names for its card ids (drawn, taken from the deck, revealed). */
function printsOf(record: GameRecord): Map<number, string> {
  const prints = new Map<number, string>()
  for (const { action } of record.nodes)
    for (const change of action.changes) {
      if (change.type === 'draw' || change.type === 'fromDeck')
        for (const c of change.cards) if (c.card) prints.set(c.id, c.card)
      if (change.type === 'reveal')
        for (const [id, print] of Object.entries(change.cards)) prints.set(Number(id), print)
    }
  return prints
}

/** Fields of an action that name a card instance. Instance ids can be renumbered when an
 *  answer changes, so the signature names the card by its print (or by nothing). */
const ID_FIELDS = ['card', 'onto', 'pokemon', 'to', 'from']

/** Each main-line node's anchor, by node number. */
export function anchorsOf(record: GameRecord): Record<number, Anchor> {
  const anchors: Record<number, Anchor> = {}
  const prints = printsOf(record)
  let turn = 0
  let nth = 0
  let seen = new Map<string, number>()
  for (const node of lineThrough(record)) {
    const {
      changes: _changes,
      flag: _flag,
      ...content
    } = record.nodes[node].action as {
      changes: unknown
      flag?: unknown
      type: string
    } & Record<string, unknown>
    for (const field of ID_FIELDS)
      if (typeof content[field] === 'number') content[field] = prints.get(content[field]) ?? '?'
    // A turn starts with its startTurn action, which is its first.
    if (content.type === 'startTurn') {
      turn += 1
      nth = 0
      seen = new Map()
    }
    const sig = JSON.stringify(content)
    const same = seen.get(sig) ?? 0
    seen.set(sig, same + 1)
    anchors[node] = { turn, sig, nth, same }
    nth += 1
  }
  return anchors
}

/** The anchors of items at nodes of `record` (null for the start, which needs none). */
export function anchorItems(items: { node: NoteAt }[], record: GameRecord): (Anchor | null)[] {
  const at = anchorsOf(record)
  return items.map((i) => (i.node === null ? null : (at[i.node] ?? null)))
}

/** The node of a rebuilt record holding the same action: at the same position of the same
 *  turn when it's the same action there, else the same one among that turn's identical
 *  actions. Null when there is none. */
function findNode(anchor: Anchor, rebuilt: Record<number, Anchor>): number | null {
  const inTurn = Object.entries(rebuilt)
    .map(([node, a]) => ({ node: Number(node), a }))
    .filter(({ a }) => a.turn === anchor.turn && a.sig === anchor.sig)
  const found =
    inTurn.find(({ a }) => a.nth === anchor.nth) ?? inTurn.find(({ a }) => a.same === anchor.same)
  return found?.node ?? null
}

/** `items` moved to the nodes of the same actions in `rebuilt`; `anchors[i]` is item i's
 *  anchor from the old record. Items at the start stay there; items whose action can't be
 *  found are in `lost`. */
export function moveToRebuilt<T extends { node: NoteAt }>(
  items: T[],
  anchors: (Anchor | null)[],
  rebuilt: GameRecord,
): { moved: T[]; lost: T[] } {
  const at = anchorsOf(rebuilt)
  const moved: T[] = []
  const lost: T[] = []
  items.forEach((item, i) => {
    if (item.node === null) return void moved.push(item)
    const anchor = anchors[i]
    const node = anchor ? findNode(anchor, at) : null
    if (node === null) lost.push(item)
    else moved.push({ ...item, node })
  })
  return { moved, lost }
}
