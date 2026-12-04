// A result's line tree (docs/replay-viewer.md, "The line tree"): one line at a time, never
// nested. Rows run top to bottom, one action each in its log sentence; a decision with options
// and a chance step are pickers, and picking another rewrites the rows below. It opens on the
// best option and, at each chance step, the likeliest group that can still reach the goal. A
// row puts its board on show as a line.
import type { ReactNode } from 'react'
import { isUnsupported, unsupportedLabel } from '../cards/support.ts'
import { Describer, type CardRef, type Part } from '../game/replay.ts'
import type { CardDb } from '../cards/db.ts'
import type { Solver } from '../game/solver.ts'
import type { Outcome } from '../game/types/Outcome.ts'
import type { LineOption } from '../game/types/LineOption.ts'
import type { LineStep } from '../game/types/LineStep.ts'
import type { LineTree } from '../game/types/LineTree.ts'
import type { Node } from '../game/types/Node.ts'
import { wholePercent } from '../odds/format.ts'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import {
  branchWords,
  chanceTitle,
  ifWords,
  lineRecord,
  optionWords,
  outcomeWords,
  type LineShown,
} from './lineTree.ts'
import { cardLookup, partsText } from './steps.ts'
import UnsupportedMark from './UnsupportedMark.tsx'

type Description = { text: Part[]; main: CardRef | null }
const cache = new WeakMap<LineTree, Map<string, Description>>()
/** Each action's sentence and thumbnail in a tree, by row (folding is the cost). */
function descriptions(tree: LineTree): Map<string, Description> {
  let found = cache.get(tree)
  if (!found) {
    found = new Map()
    cache.set(tree, found)
  }
  return found
}

/** What each picker shows, by its key; a picker not in it shows its first entry (the best
 *  option, the likeliest group that can reach the goal). A chance step's "no way" is -1. */
export type TreePicks = ReadonlyMap<string, number>

/** A picker's entry with no way to the goal. */
const NO_WAY = -1

/** One row of the line: an action, a picker, or the line's end. */
type Row =
  | { kind: 'action'; key: string; upTo: Node[] }
  | {
      kind: 'picker'
      key: string
      label: string
      entries: { value: number; text: string; disabled?: boolean }[]
      value: number
      example?: string
    }
  | { kind: 'end'; key: string; text: string }

export default function LineTreeView({
  goal,
  tree,
  solver,
  picks,
  onPick,
  shownRow,
  onShow,
}: {
  goal: number
  tree: LineTree
  solver: Solver
  picks: TreePicks
  onPick(key: string, value: number): void
  /** The row whose line is on the board. */
  shownRow: string | null
  onShow(line: LineShown): void
}) {
  const v = useViewer()
  const db = v.db
  const described = descriptions(tree)
  const describe = (key: string, nodes: Node[]) => {
    const known = described.get(key)
    if (known) return known
    const record = lineRecord(tree, nodes)
    const at = record.nodes.length - 1
    const before = at === 0 ? solver.fold({ ...record, nodes: [] }) : solver.fold(record, at - 1)
    const after = solver.fold(record, at)
    const d = new Describer(record.viewpoint, before, after, cardLookup(db))
    const action = record.nodes[at].action
    const out = { text: d.action(action), main: d.mainCard(action) }
    described.set(key, out)
    return out
  }

  // The line as picked: its rows, every node along it, and what was picked on the way.
  const rows: Row[] = []
  const line: Node[] = []
  const labels: string[] = []
  const actions = (nodes: Node[], key: string) => {
    for (const node of nodes) {
      line.push(node)
      rows.push({ kind: 'action', key: `${key}:${line.length}`, upTo: [...line] })
    }
  }
  let step: LineStep | null = tree.root
  let key = 'r'
  while (step) {
    switch (step.step) {
      case 'command':
      case 'choice':
        actions(step.nodes, key)
        step = step.next
        break
      case 'options': {
        const at = `${key}o`
        const value = Math.min(picks.get(at) ?? 0, step.options.length - 1)
        const option: LineOption = step.options[value]
        rows.push({
          kind: 'picker',
          key: at,
          label: 'Options',
          entries: step.options.map((o, i) => ({
            value: i,
            text: `${optionWords(db, o)} · ${wholePercent(o.odds)}`,
          })),
          value,
        })
        labels.push(optionWords(db, option))
        key = `${at}${value}`
        step = option.line
        break
      }
      case 'chance': {
        const at = `${key}c`
        const chance: Extract<LineStep, { step: 'chance' }> = step
        const entries: Extract<Row, { kind: 'picker' }>['entries'] = chance.outcomes.map(
          (o, i) => ({
            value: i,
            text: `${branchWords(db, o)}${unsupportedMark(db, o.outcome)} · ${wholePercent(o.chance)} → ${wholePercent(o.odds)}`,
            disabled: !o.next,
          }),
        )
        if (chance.others)
          entries.push({
            value: chance.outcomes.length,
            text: `${chance.others.count} others · ${wholePercent(chance.others.chance)} → ${wholePercent(chance.others.odds)}`,
            disabled: true,
          })
        if (chance.noWay)
          entries.push({
            value: NO_WAY,
            text: `No way to the goal · ${wholePercent(chance.noWay.chance)}`,
          })
        const asked = picks.get(at) ?? 0
        const value =
          asked === NO_WAY && chance.noWay
            ? NO_WAY
            : chance.outcomes[asked]?.next
              ? asked
              : chance.outcomes.findIndex((o) => o.next)
        const branch = value >= 0 ? chance.outcomes[value] : undefined
        rows.push({
          kind: 'picker',
          key: at,
          label: chanceTitle(chance.kind),
          entries,
          value,
          example:
            branch?.group && branch.outcome.kind === 'cards'
              ? `For example: ${outcomeWords(db, branch.outcome)}`
              : undefined,
        })
        if (!branch?.next) {
          rows.push({ kind: 'end', key: `${at}:end`, text: "Can't reach the goal" })
          step = null
          break
        }
        labels.push(
          ifWords(db, chance.kind, branch.outcome, branch.chance, branchWords(db, branch)),
        )
        key = `${at}${value}`
        actions(branch.nodes, key)
        step = branch.next
        break
      }
      case 'end':
        rows.push({
          kind: 'end',
          key: `${key}:end`,
          text: step.reached ? 'Goal reached' : "Can't reach the goal",
        })
        step = null
        break
    }
  }

  const label = lineLabel(labels)
  const render = (row: Row): ReactNode => {
    switch (row.kind) {
      case 'action': {
        const id = `${goal}:${row.key}`
        const { text, main } = describe(row.key, row.upTo)
        const words = partsText(db, text)
        return (
          <li key={row.key} className={`line-row${shownRow === id ? ' shown' : ''}`}>
            <button
              type="button"
              className="line-jump"
              aria-current={shownRow === id ? 'true' : undefined}
              aria-label={`${words}${main ? unsupportedLabel(db, main.print) : ''}. Show it`}
              onClick={() =>
                onShow({
                  goal,
                  row: id,
                  record: lineRecord(tree, line),
                  count: line.length,
                  at: row.upTo.length,
                  label,
                })
              }
            >
              <span className="line-thumb">
                {main && <CardFace db={db} print={main.print} />}
                {main && <UnsupportedMark db={db} print={main.print} />}
              </span>
              <span>{words}</span>
            </button>
          </li>
        )
      }
      case 'picker':
        return (
          <li key={row.key} className="line-picker">
            <select
              aria-label={row.label}
              value={row.value}
              onChange={(e) => onPick(row.key, Number(e.target.value))}
            >
              {row.entries.map((entry) => (
                <option key={entry.value} value={entry.value} disabled={entry.disabled}>
                  {entry.text}
                </option>
              ))}
            </select>
            {row.example && <span className="line-example muted small">{row.example}</span>}
          </li>
        )
      case 'end':
        return (
          <li key={row.key} className="line-end">
            {row.text}
          </li>
        )
    }
  }

  return (
    <ul className="line-tree" aria-label="Line tree">
      {rows.map(render)}
    </ul>
  )
}

/** " (unsupported)" after a draw with an unsupported card. */
function unsupportedMark(db: CardDb, outcome: Outcome): string {
  return outcome.kind === 'cards' && outcome.value.some((p) => isUnsupported(db, p))
    ? ' (unsupported)'
    : ''
}

/** The line's label: what was picked on the way ("Play Judge, then if you draw Riolu (34%)"),
 *  or "The best line" with nothing to pick. */
function lineLabel(labels: string[]): string {
  if (labels.length === 0) return 'The best line'
  const text = labels.map((l) => l.charAt(0).toLowerCase() + l.slice(1)).join(', then ')
  return text.charAt(0).toUpperCase() + text.slice(1)
}
