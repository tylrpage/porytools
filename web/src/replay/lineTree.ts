// The line tree's words and lines (docs/replay-viewer.md, "The line tree"): what a chance
// outcome says, and a line as a record to show on the board.
import type { CardDb } from '../cards/db.ts'
import { wholePercent } from '../odds/format.ts'
import { Describer } from '../game/replay.ts'
import type { Solver } from '../game/solver.ts'
import { cardLookup, partsText } from './steps.ts'
import type { GameRecord } from '../game/solver.ts'
import type { ChanceBranch } from '../game/types/ChanceBranch.ts'
import type { ChanceStep } from '../game/types/ChanceStep.ts'
import type { GroupCards } from '../game/types/GroupCards.ts'
import type { LineOption } from '../game/types/LineOption.ts'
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
  /** What was picked on its way: "Play Judge, then if you draw Riolu (34%)". */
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

/** An example hand's cards by name with their counts ("2 Fighting Gong"), each marked when
 *  the group's name counts it (`named`: the prints it counts). */
export function exampleParts(
  db: CardDb,
  prints: string[],
  named: readonly string[],
): { text: string; named: boolean }[] {
  const counts = new Map<string, { n: number; named: boolean }>()
  for (const print of prints) {
    const name = db.cardOfPrint(print)?.name ?? db.printLabel(print)
    const seen = counts.get(name) ?? { n: 0, named: false }
    counts.set(name, { n: seen.n + 1, named: seen.named || named.includes(print) })
  }
  return [...counts].map(([name, { n, named }]) => ({
    text: n === 1 ? name : `${n} ${name}`,
    named,
  }))
}

/** An option's picker words: "Play Ultra Ball", "Keep Ultra Ball for the shuffle", "Use Lunar
 *  Cycle", "Use Lunar Cycle after the Supporter" (the Ability's name when the card has one),
 *  "Retreat into Mega Lucario ex". With its target (alike options collapsed into it with
 *  different odds): "Retreat into Mega Lucario ex (Bench 2)", "Attach Basic Fighting Energy to
 *  Riolu (Active)". */
export function optionWords(db: CardDb, option: LineOption): string {
  const words = playWords(db, option)
  const { target } = option
  if (!target) return words
  const slot = target.slot === 'active' ? 'Active' : `Bench ${target.slot.bench}`
  const onto = db.cardOfPrint(target.print)?.name ?? db.printLabel(target.print)
  switch (option.play) {
    case 'attach':
      return `${words} to ${onto} (${slot})`
    case 'play':
      return `${words} onto ${onto} (${slot})`
    default:
      return `${words} (${slot})`
  }
}

function playWords(db: CardDb, option: LineOption): string {
  const card = db.cardOfPrint(option.print)
  const name = card?.name ?? db.printLabel(option.print)
  switch (option.play) {
    case 'play':
      return `Play ${name}`
    case 'bench':
      return `Bench ${name}`
    case 'useAbility':
      return card && 'abilities' in card && card.abilities.length === 1
        ? `Use ${card.abilities[0].name}`
        : `Use ${name}'s Ability`
    case 'take':
      return `Take ${name}`
    case 'takeNothing':
      return 'Take nothing'
    case 'keep':
      return `Keep ${name} for the shuffle`
    case 'keepAbility':
      return card && 'abilities' in card && card.abilities.length === 1
        ? `Use ${card.abilities[0].name} after the Supporter`
        : `Use ${name}'s Ability after the Supporter`
    case 'attach':
      return `Attach ${name}`
    case 'keepAttach':
      return `Attach ${name} after the Supporter`
    case 'retreat':
      return `Retreat into ${name}`
  }
}

/** A draw group by its outs: "Riolu, a search for Solrock", "2 Riolu", "No outs". A class of
 *  many alike cards (more than two names) reads "5 other cards"; the example hand names them.
 *  Thinnable cards the draw kept apart come after the outs, as drawn ("No outs, Hariyama
 *  drawn"). `thinning`: the cards drawn that its line plays to thin the deck ("Riolu, 1
 *  thinning card"), which tell apart groups with the same outs. */
export function groupWords(db: CardDb, group: GroupCards[], thinning = 0): string {
  const thin = thinning > 0 ? [`${thinning} thinning ${thinning === 1 ? 'card' : 'cards'}`] : []
  const cards = (g: GroupCards) => {
    const names = [...new Set(g.prints.map((p) => db.cardOfPrint(p)?.name ?? db.printLabel(p)))]
    if (!g.search && !g.oneOf && names.length > 2)
      return `${g.count} other ${g.count === 1 ? 'card' : 'cards'}`
    const of = names.join(' or ')
    if (g.search) return g.count === 1 ? `a search for ${of}` : `${g.count} searches for ${of}`
    return g.count === 1 ? of : `${g.count} ${of}`
  }
  const outs = group.filter((g) => !g.thinnable).map(cards)
  const drawn = group.filter((g) => g.thinnable).map((g) => `${cards(g)} drawn`)
  if (outs.length === 0) return ['No outs', ...drawn, ...thin].join(', ')
  const text = [...outs, ...drawn, ...thin].join(', ')
  return text.charAt(0).toUpperCase() + text.slice(1)
}

/** What a chance branch drew: its group by its outs, or (a tree without groups) its cards. */
export function branchWords(db: CardDb, branch: ChanceBranch): string {
  return branch.group
    ? groupWords(db, branch.group, branch.thinning ?? 0)
    : outcomeWords(db, branch.outcome)
}

/** The chance row's title. */
export function chanceTitle(kind: ChanceStep): string {
  if (kind === 'opponentsChoice') return "Your opponent's choice (each as likely)"
  return kind === 'draw' ? 'Draw' : kind === 'prizes' ? 'Your prizes' : 'Coin flip'
}

/** "If you draw Rare Candy (34%)", for the log's branch and the line's label. `what`: the
 *  outcome's words, when not its cards (a draw group's name). */
export function ifWords(
  db: CardDb,
  kind: ChanceStep,
  outcome: Outcome,
  chance: number,
  what = outcomeWords(db, outcome),
): string {
  const p = wholePercent(chance)
  if (kind === 'draw') return `If you draw ${lowerFirst(what)} (${p})`
  // A Prizes group is named by the goal cards it leaves in the deck (M6a 09).
  if (kind === 'prizes') return `If your deck still has ${what} (${p})`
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
    case 'options':
      return likeliestNodes(step.options[0].line)
    case 'end':
      return []
  }
}

/** The tree's record with `nodes` after it. */
export function lineRecord(tree: LineTree, nodes: Node[]): GameRecord {
  return { ...tree.record, nodes: [...tree.record.nodes, ...nodes] }
}

/** The line's actions as log sentences, following each chance step's likeliest outcome (the
 *  feedback JSON's `answer.line`). */
export function lineSentences(db: CardDb, solver: Solver, tree: LineTree): string[] {
  const nodes = likeliestNodes(tree.root)
  const record = lineRecord(tree, nodes)
  const first = tree.record.nodes.length
  return nodes.map((_, j) => {
    const at = first + j
    const before = at === 0 ? solver.fold({ ...record, nodes: [] }) : solver.fold(record, at - 1)
    const after = solver.fold(record, at)
    const d = new Describer(record.viewpoint, before, after, cardLookup(db))
    return partsText(db, d.action(record.nodes[at].action))
  })
}

/** The text with its first letter lower case ("A search for Riolu" → "a search for Riolu"). A
 *  card name never starts a group's words lower case: only its "A search" / "No outs". */
function lowerFirst(text: string): string {
  return /^(A search|No outs|\d+ searches)/.test(text)
    ? text.charAt(0).toLowerCase() + text.slice(1)
    : text
}

/** A picker's entry with no way to the goal (a chance step's "No way to the goal"). */
export const NO_WAY = -1

/** The key of the picker at an options step (`key` the line's key there) and of its option. */
export const optionsKey = (key: string) => `${key}o`
/** The key of the picker at a chance step and of its group. */
export const chanceKey = (key: string) => `${key}c`

/** The odds with the options picked (`picks` by picker key; the best where none is picked),
 *  every draw group weighted by its chance: the odds of playing the way the player chose. */
export function picksOdds(step: LineStep, picks: ReadonlyMap<string, number>, key = 'r'): number {
  switch (step.step) {
    case 'command':
    case 'choice':
      return picksOdds(step.next, picks, key)
    case 'options': {
      const at = optionsKey(key)
      const value = Math.min(picks.get(at) ?? 0, step.options.length - 1)
      return picksOdds(step.options[value].line, picks, `${at}${value}`)
    }
    case 'chance': {
      const at = chanceKey(key)
      return step.outcomes.reduce(
        (sum, o, i) => sum + o.chance * (o.next ? picksOdds(o.next, picks, `${at}${i}`) : o.odds),
        0,
      )
    }
    case 'end':
      return step.reached ? 1 : 0
  }
}

/** The words over a chance step's picker: "If you draw", "If your deck still has". */
export function ifCaption(kind: ChanceStep): string {
  if (kind === 'draw') return 'If you draw'
  if (kind === 'prizes') return 'If your deck still has'
  if (kind === 'opponentsChoice') return 'If your opponent chooses (each as likely)'
  return 'If the coin flip is'
}
