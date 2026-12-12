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
import type { Command } from '../game/types/Command.ts'
import type { LineOption } from '../game/types/LineOption.ts'
import type { LineStep } from '../game/types/LineStep.ts'
import type { LineTree } from '../game/types/LineTree.ts'
import type { Node } from '../game/types/Node.ts'
import { wholePercent } from '../odds/format.ts'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import {
  branchWords,
  chanceKey,
  ifCaption,
  ifWords,
  NO_WAY,
  optionsKey,
  lineRecord,
  exampleParts,
  optionWords,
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

/** One row of the line: an action, a picker, or the line's end. */
type Row =
  | { kind: 'action'; key: string; upTo: Node[] }
  /** A play whose action waits for a chance step, with no record node in this line ("No way
   *  to the goal" picked, or a draw after the goal holds, not shown): its card, in words. */
  | { kind: 'play'; key: string; print: string; text: string }
  | {
      kind: 'picker'
      key: string
      /** A decision the player makes (options), or a chance step's groups to look at. */
      choice: boolean
      label: string
      entries: { value: number; text: string; disabled?: boolean }[]
      value: number
      /** The example hand of the group picked, each card marked when its name counts it. */
      example?: { text: string; named: boolean }[]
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

  /** A command's play in words ("Play Lillie's Determination", "Attach Enriching Energy to
   *  Riolu"), from the board after `nodes`. */
  const playWords = (command: Command, nodes: Node[]) => {
    if (command.command === 'useStadium') {
      const state = solver.fold(lineRecord(tree, nodes))
      const stadium = state.stadium[state.stadium.length - 1]
      const print = stadium === undefined ? undefined : state.cards[stadium]?.card
      if (!print) return null
      return { print, text: `Use ${db.cardOfPrint(print)?.name ?? db.printLabel(print)}` }
    }
    const id =
      command.command === 'playCard' ||
      command.command === 'playBasic' ||
      command.command === 'attachEnergy'
        ? command.card
        : command.command === 'useAbility'
          ? command.pokemon
          : null
    if (id === null) return null
    const cards = solver.fold(lineRecord(tree, nodes)).cards
    const nameOf = (print: string) => db.cardOfPrint(print)?.name ?? db.printLabel(print)
    const print = cards[id]?.card
    if (!print) return null
    const name = nameOf(print)
    if (command.command === 'attachEnergy') {
      const onto = cards[command.onto]?.card
      return { print, text: onto ? `Attach ${name} to ${nameOf(onto)}` : `Attach ${name}` }
    }
    const verb =
      command.command === 'playCard' ? 'Play' : command.command === 'playBasic' ? 'Bench' : 'Use'
    return {
      print,
      text: command.command === 'useAbility' ? `Use ${name}'s Ability` : `${verb} ${name}`,
    }
  }

  // The line as picked: its rows, every node along it, and what was picked on the way.
  const rows: Row[] = []
  const line: Node[] = []
  const labels: string[] = []
  // The option picked and the rows of its own plays (owner, 2026-12-04: the plays made only
  // because it was picked), drawn as one group: how many of its steps are still to come, and
  // whether one of them waits for a draw whose row it finishes.
  let group: { left: number; waiting: boolean } | null = null
  const inOption = new Set<string>()
  const optionEnd = new Set<string>()
  const push = (row: Row) => {
    rows.push(row)
    if (group) inOption.add(row.key)
  }
  const close = () => {
    const last = rows.findLast((r) => inOption.has(r.key))
    if (group && last) optionEnd.add(last.key)
    group = null
  }
  const actions = (nodes: Node[], key: string) => {
    for (const node of nodes) {
      line.push(node)
      push({ kind: 'action', key: `${key}:${line.length}`, upTo: [...line] })
    }
  }
  // The last play whose action is still waiting (no node yet): shown before a chance step it
  // causes when the line picked has no node for it.
  let waiting: { print: string; text: string } | null = null
  let step: LineStep | null = tree.root
  let key = 'r'
  while (step) {
    switch (step.step) {
      case 'command':
      case 'choice':
        if (group && group.left === 0) close()
        if (group) {
          group.left--
          group.waiting = step.nodes.length === 0 && (step.step === 'command' || group.waiting)
        }
        if (step.nodes.length > 0) waiting = null
        else if (step.step === 'command') waiting = playWords(step.command, line) ?? waiting
        actions(step.nodes, key)
        step = step.next
        break
      case 'options': {
        const at = optionsKey(key)
        const value = Math.min(picks.get(at) ?? 0, step.options.length - 1)
        const option: LineOption = step.options[value]
        const after = `${at}${value}`
        close()
        // Options that answer a choice of a play in progress (a search's pick) come after
        // that play's row, which the answer finishes.
        let rest: LineStep = option.line
        let own = option.steps
        if (rest.step === 'choice' && rest.nodes.length > 0) {
          actions(rest.nodes, after)
          waiting = null
          rest = rest.next
          own = Math.max(0, own - 1)
        }
        group = { left: own, waiting: false }
        push({
          kind: 'picker',
          key: at,
          choice: true,
          label: 'Your play',
          entries: step.options.map((o, i) => ({
            value: i,
            text: `${optionWords(db, o)} · ${wholePercent(o.odds)}`,
          })),
          value,
        })
        labels.push(optionWords(db, option))
        key = after
        step = rest
        break
      }
      case 'chance': {
        const at = chanceKey(key)
        const chance: Extract<LineStep, { step: 'chance' }> = step
        const entries: Extract<Row, { kind: 'picker' }>['entries'] = chance.outcomes.map(
          (o, i) => ({
            value: i,
            text: `${branchWords(db, o)}${unsupportedMark(db, o.outcome)} · ${wholePercent(o.chance)} → ${wholePercent(o.odds)}`,
            disabled: !o.next,
          }),
        )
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
        // The play that causes the chance comes first: its row (its sentence names what the
        // group drew), or with no node in this line, the play in words.
        const after = `${at}${value}`
        // A play of the option that waits for this draw keeps its row in the option's group.
        if (group && !group.waiting) close()
        if (branch?.next) actions(branch.nodes, after)
        else if (waiting) push({ kind: 'play', key: `${at}:play`, ...waiting })
        waiting = null
        close()
        push({
          kind: 'picker',
          key: at,
          choice: false,
          label: ifCaption(chance.kind),
          entries,
          value,
          // A Prizes group's example cards are prizes, not what its name counts (what it
          // leaves in the deck): none shown.
          example:
            branch?.group && branch.outcome.kind === 'cards' && chance.kind !== 'prizes'
              ? exampleParts(db, branch.outcome.value, branch.named ?? [])
              : undefined,
        })
        if (!branch?.next) {
          push({ kind: 'end', key: `${at}:end`, text: "Can't reach the goal" })
          step = null
          break
        }
        labels.push(
          ifWords(db, chance.kind, branch.outcome, branch.chance, branchWords(db, branch)),
        )
        key = after
        step = branch.next
        break
      }
      case 'end':
        // A play whose draw comes once the goal holds ends the line (M6b 21): its row, then
        // the end.
        if (waiting) push({ kind: 'play', key: `${key}:play`, ...waiting })
        waiting = null
        close()
        push({
          kind: 'end',
          key: `${key}:end`,
          text: step.reached ? 'Goal reached' : "Can't reach the goal",
        })
        step = null
        break
    }
  }
  close()

  const label = lineLabel(labels)
  /** The classes of a row in an option's group. */
  const grouped = (key: string) =>
    `${inOption.has(key) ? ' in-option' : ''}${optionEnd.has(key) ? ' option-end' : ''}`
  const render = (row: Row): ReactNode => {
    switch (row.kind) {
      case 'action': {
        const id = `${goal}:${row.key}`
        const { text, main } = describe(row.key, row.upTo)
        const words = partsText(db, text)
        return (
          <li
            key={row.key}
            className={`line-row${shownRow === id ? ' shown' : ''}${grouped(row.key)}`}
          >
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
      case 'play':
        return (
          <li key={row.key} className={`line-row${grouped(row.key)}`}>
            <span className="line-jump">
              <span className="line-thumb">
                <CardFace db={db} print={row.print} />
              </span>
              <span>{row.text}</span>
            </span>
          </li>
        )
      case 'picker':
        return (
          <li
            key={row.key}
            className={`line-picker ${row.choice ? 'choice' : 'outcome'}${grouped(row.key)}`}
          >
            <label htmlFor={`${goal}:${row.key}`}>{row.label}</label>
            <select
              id={`${goal}:${row.key}`}
              value={row.value}
              onChange={(e) => onPick(row.key, Number(e.target.value))}
            >
              {row.entries.map((entry) => (
                <option key={entry.value} value={entry.value} disabled={entry.disabled}>
                  {entry.text}
                </option>
              ))}
            </select>
            {row.example && (
              <span className="line-example muted small">
                For example:{' '}
                {row.example.map((part, i) => (
                  <span key={i}>
                    {i > 0 && ', '}
                    {part.named ? <span className="line-example-out">{part.text}</span> : part.text}
                  </span>
                ))}
              </span>
            )}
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
