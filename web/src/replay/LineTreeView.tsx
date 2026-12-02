// A result's line tree (docs/replay-viewer.md, "The line tree"): an indented outline of the
// best line, one row per action in its log sentence, chance steps with their outcomes
// likeliest first, opened along the likeliest line. A row puts its board on show as a line.
import type { ReactNode } from 'react'
import { isUnsupported, unsupportedLabel } from '../cards/support.ts'
import { Describer, type CardRef, type Part } from '../game/replay.ts'
import type { Solver } from '../game/solver.ts'
import type { ChanceBranch } from '../game/types/ChanceBranch.ts'
import type { LineStep } from '../game/types/LineStep.ts'
import type { LineTree } from '../game/types/LineTree.ts'
import type { Node } from '../game/types/Node.ts'
import { wholePercent } from '../odds/format.ts'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import {
  chanceMore,
  chanceTitle,
  chanceWords,
  ifWords,
  likeliestNodes,
  lineRecord,
  outcomeWords,
  type LineShown,
} from './lineTree.ts'
import { cardLookup, partsText } from './steps.ts'
import UnsupportedMark from './UnsupportedMark.tsx'

/** Outcomes shown before "n more". */
const TOP = 4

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

/** Rows folded or unfolded by hand, by row key; the rest follow the likeliest line. */
export type TreeOpen = ReadonlyMap<string, boolean>

export default function LineTreeView({
  goal,
  tree,
  solver,
  open,
  onToggle,
  shownRow,
  onShow,
}: {
  goal: number
  tree: LineTree
  solver: Solver
  open: TreeOpen
  onToggle(key: string, open: boolean): void
  /** The row whose line is on the board. */
  shownRow: string | null
  onShow(line: LineShown): void
}) {
  const v = useViewer()
  const db = v.db
  // Each action's sentence and thumbnail, by the line's nodes up to it (folding is the cost).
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
  const isOpen = (key: string, byDefault: boolean) => open.get(key) ?? byDefault
  const show = (row: string, nodes: Node[], at: number, labels: string[]) =>
    onShow({
      goal,
      row,
      record: lineRecord(tree, nodes),
      count: nodes.length,
      at,
      label: labels.length > 0 ? labels.join(', then ') : 'The best line',
    })

  /** The rows of a line from `step` on: `path` is the line's nodes before it. */
  const rows = (step: LineStep, path: Node[], key: string, labels: string[]): ReactNode[] => {
    switch (step.step) {
      case 'command':
      case 'choice': {
        const rest = [...path, ...step.nodes, ...likeliestNodes(step.next)]
        return [
          ...actionRows(step.nodes, path, rest, labels),
          ...rows(step.next, [...path, ...step.nodes], key, labels),
        ]
      }
      case 'end':
        return [
          <li key={`${key}:end`} className="line-end">
            {step.reached ? 'Goal reached' : "Can't reach the goal"}
          </li>,
        ]
      case 'chance':
        return [chanceRow(step, path, key, labels)]
    }
  }

  /** One row per action the nodes finish. `line`: the nodes of the line the rows open. */
  const actionRows = (nodes: Node[], path: Node[], line: Node[], labels: string[]) =>
    nodes.map((_, j) => {
      const upTo = [...path, ...nodes.slice(0, j + 1)]
      const row = `${goal}:${labels.join('|')}:${upTo.length}`
      const { text, main } = describe(row, upTo)
      const words = partsText(db, text)
      return (
        <li key={row} className={`line-row${shownRow === row ? ' shown' : ''}`}>
          <button
            type="button"
            className="line-jump"
            aria-current={shownRow === row ? 'true' : undefined}
            aria-label={`${words}${main ? unsupportedLabel(db, main.print) : ''}. Show it`}
            onClick={() => show(row, line, upTo.length, labels)}
          >
            <span className="line-thumb">
              {main && <CardFace db={db} print={main.print} />}
              {main && <UnsupportedMark db={db} print={main.print} />}
            </span>
            <span>{words}</span>
          </button>
        </li>
      )
    })

  const chanceRow = (
    step: Extract<LineStep, { step: 'chance' }>,
    path: Node[],
    key: string,
    labels: string[],
  ) => {
    const outcome = (o: ChanceBranch, i: number) => {
      const words = outcomeWords(db, o.outcome)
      const marked =
        o.outcome.kind === 'cards' && o.outcome.value.some((p) => isUnsupported(db, p))
          ? ' (unsupported)'
          : ''
      const text = `${words}${marked} · ${chanceWords(o.chance, step.samples)} · then ${wholePercent(o.odds)}`
      const next = o.next
      if (!next)
        return (
          <li key={i} className="line-outcome">
            <span className="line-plain">{text}</span>
          </li>
        )
      const branch = `${key}/${i}`
      const unfolded = isOpen(branch, i === 0)
      const more = [...labels, ifWords(db, step.kind, o.outcome, o.chance, step.samples)]
      const row = `${goal}:${more.join('|')}:${path.length + o.nodes.length}`
      const after = [...path, ...o.nodes]
      return (
        <li key={i} className="line-outcome">
          <div className={`line-row${shownRow === row ? ' shown' : ''}`}>
            <button
              type="button"
              className="line-fold"
              aria-expanded={unfolded}
              aria-label={`${unfolded ? 'Fold' : 'Unfold'} ${words}`}
              onClick={() => onToggle(branch, !unfolded)}
            >
              {unfolded ? '▾' : '▸'}
            </button>
            <button
              type="button"
              className="line-jump"
              aria-current={shownRow === row ? 'true' : undefined}
              onClick={() => show(row, [...after, ...likeliestNodes(next)], after.length, more)}
            >
              {text}
            </button>
          </div>
          {unfolded && (
            <ul>
              {actionRows(o.nodes, path, [...after, ...likeliestNodes(next)], more)}
              {rows(next, after, branch, more)}
            </ul>
          )}
        </li>
      )
    }
    const moreKey = `${key}+more`
    const showMore = isOpen(moreKey, false)
    const hidden = Math.max(0, step.outcomes.length - TOP) + (step.others?.count ?? 0)
    return (
      <li key={`${key}:chance`} className="line-chance">
        <span className="line-chance-title">{chanceTitle(step.kind, step.samples)}</span>
        <ul>
          {step.outcomes.slice(0, TOP).map(outcome)}
          {hidden > 0 && !showMore && (
            <li className="line-outcome">
              <button type="button" className="link" onClick={() => onToggle(moreKey, true)}>
                {chanceMore(step.kind, hidden)}
              </button>
            </li>
          )}
          {showMore && step.outcomes.slice(TOP).map((o, i) => outcome(o, i + TOP))}
          {showMore && step.others && (
            <li className="line-outcome">
              <span className="line-plain">
                {step.others.count} others · {chanceWords(step.others.chance, step.samples)} ·
                then{' '}
                {wholePercent(step.others.odds)}
              </span>
            </li>
          )}
          {step.noWay && (
            <li className="line-outcome">
              <span className="line-plain">
                Anything else · {chanceWords(step.noWay.chance, step.samples)} · 0%
              </span>
            </li>
          )}
        </ul>
      </li>
    )
  }

  return (
    <ul className="line-tree" aria-label="Line tree">
      {rows(tree.root, [], 'r', [])}
    </ul>
  )
}
