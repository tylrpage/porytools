// The line tree's words and lines (docs/replay-viewer.md, "The line tree"): what a chance
// outcome says, and a line as a record to show on the board.
import type { CardDb } from '../cards/db.ts'
import { wholePercent } from '../odds/format.ts'
import type { GameRecord } from '../game/solver.ts'
import type { ChanceStep } from '../game/types/ChanceStep.ts'
import type { LineStep } from '../game/types/LineStep.ts'
import type { LineTree } from '../game/types/LineTree.ts'
import type { Node } from '../game/types/Node.ts'
import type { Outcome } from '../game/types/Outcome.ts'

/** A line opened on the board: the tree's record with the line's nodes after it. */
export interface LineShown {
  /** The goal whose tree it's from. */
  goal: number
  /** The row shown, highlighted in the tree. */
  row: string
  record: GameRecord
  /** The line's nodes after the tree's record. */
  count: number
  /** How many of the line's nodes after the analysed node are played at the row. */
  at: number
  /** "If you draw Rare Candy (34%)". */
  label: string
}

/** The cards of an outcome by name ("Rare Candy, 2 Riolu"), or the coin. */
export function outcomeWords(db: CardDb, outcome: Outcome): string {
  if (outcome.kind === 'coin') return outcome.value === 'heads' ? 'Heads' : 'Tails'
  if (outcome.value.length === 0) return 'Nothing'
  const counts = new Map<string, number>()
  for (const print of outcome.value) {
    const name = db.cardOfPrint(print)?.name ?? db.printLabel(print)
    counts.set(name, (counts.get(name) ?? 0) + 1)
  }
  return [...counts].map(([name, n]) => (n === 1 ? name : `${n} ${name}`)).join(', ')
}

/** The chance row's title. `samples`: an estimate's step worked out from that many of its
 *  outcomes, drawn by their chance ("Draw · 400 picked by their chance"). */
export function chanceTitle(kind: ChanceStep, samples?: number): string {
  if (kind === 'opponentsChoice') return "Your opponent's choice (each as likely)"
  const title = kind === 'draw' ? 'Draw' : kind === 'prizes' ? 'Your prizes' : 'Coin flip'
  return samples === undefined ? title : `${title} · ${samples} picked by their chance`
}

/** An outcome's chance as a row shows it: "34%", or in an estimate's step how many of its
 *  picks it was ("3 of 400"). */
export function chanceWords(chance: number, samples?: number): string {
  return samples === undefined
    ? wholePercent(chance)
    : `${Math.round(chance * samples)} of ${samples}`
}

/** "draws", "prize sets" or "flips": what "n more" counts. */
export function chanceMore(kind: ChanceStep, n: number): string {
  const word =
    kind === 'draw'
      ? 'draw'
      : kind === 'prizes'
        ? 'prize set'
        : kind === 'opponentsChoice'
          ? 'choice'
          : 'flip'
  return `${n} more ${n === 1 ? word : `${word}s`}`
}

/** "If you draw Rare Candy (34%)", for the log's branch and the line's label. */
export function ifWords(
  db: CardDb,
  kind: ChanceStep,
  outcome: Outcome,
  chance: number,
  samples?: number,
): string {
  const what = outcomeWords(db, outcome)
  const p = chanceWords(chance, samples)
  if (kind === 'draw') return `If you draw ${what} (${p})`
  if (kind === 'prizes') return `If your prizes are ${what} (${p})`
  if (kind === 'opponentsChoice') return `If your opponent chooses ${what} (${p})`
  return `If it's ${what.toLowerCase()} (${p})`
}

/** The nodes of the line from a step on, following each chance step's likeliest outcome. */
export function likeliestNodes(step: LineStep): Node[] {
  switch (step.step) {
    case 'command':
    case 'choice':
      return [...step.nodes, ...likeliestNodes(step.next)]
    case 'chance': {
      const first = step.outcomes[0]
      return first?.next ? [...first.nodes, ...likeliestNodes(first.next)] : []
    }
    case 'end':
      return []
  }
}

/** The tree's record with `nodes` after it. */
export function lineRecord(tree: LineTree, nodes: Node[]): GameRecord {
  return { ...tree.record, nodes: [...tree.record.nodes, ...nodes] }
}
