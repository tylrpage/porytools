// Goals as the builder makes them (docs/replay-viewer.md, The goal builder): the builder's
// rows (as the Study keeps them) become the solver's `Goal` and the goal in words.
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import { cardOptions, type CardOption } from '../components/cardOptions.ts'
import { BUILT_IN_GROUPS, builtInGroups, copiesIn, type NamedGroup } from '../odds/groups.ts'
import type { GoalPart, InPlayWhere, StudyGroup } from './study.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { sortEntries } from '../deck/order.ts'
import type { GameRecord, State } from '../game/solver.ts'
import type { Goal } from '../game/types/Goal'

/** A row against the cards a player can name: a card or group as its picker option. */
export type ResolvedPart =
  | { part: 'inHand'; option: CardOption; atLeast: number }
  | { part: 'inPlay'; option: CardOption; atLeast: number; where: InPlayWhere }
  | Exclude<GoalPart, { part: 'inHand' | 'inPlay' }>

/** What the builder can offer for a player's cards. */
export interface PartChoices {
  /** The deck's cards and groups, the custom groups included. */
  options: CardOption[]
  /** The groups for the card picker: built-in, then custom. */
  groups: NamedGroup[]
  /** Pokémon names in the site's card order, each with its attacks (every print's, by name). */
  pokemon: { name: string; attacks: string[] }[]
  /** The types of the Basic Energy in the deck. */
  energyTypes: string[]
  /** How many cards of the deck are among these. */
  copies(ids: ReadonlySet<string>): number
  /** How many Energy cards of the deck provide this type (any, with null). */
  energyCards(energy: string | null): number
  /** Whether these cards are all Stadiums (In play only, never Active or Bench). */
  stadiums(ids: ReadonlySet<string>): boolean
}

/** A goal's custom groups as picker groups, over the cards the player can name. */
export function namedGroups(entries: DeckEntry[], groups: readonly StudyGroup[]): NamedGroup[] {
  const ids = new Set(entries.map((e) => e.card.id))
  return groups.map((g) => ({
    key: g.key,
    name: g.name,
    ids: new Set(g.cards.filter((id) => ids.has(id))),
  }))
}

/** Custom groups as the Study keeps them: only those with cards. */
export function studyGroups(groups: readonly NamedGroup[]): StudyGroup[] {
  return groups
    .filter((g) => g.ids.size > 0)
    .map((g) => ({ key: g.key, name: g.name, cards: [...g.ids] }))
}

export function partChoices(entries: DeckEntry[], custom: NamedGroup[] = []): PartChoices {
  const pokemon: PartChoices['pokemon'] = []
  for (const { card } of entries) {
    if (card.kind !== 'pokemon') continue
    let entry = pokemon.find((p) => p.name === card.name)
    if (!entry) pokemon.push((entry = { name: card.name, attacks: [] }))
    for (const a of card.attacks) if (!entry.attacks.includes(a.name)) entry.attacks.push(a.name)
  }
  const energyTypes: string[] = []
  for (const { card } of entries)
    if (card.kind === 'energy' && card.provides && !energyTypes.includes(card.provides))
      energyTypes.push(card.provides)
  const provides = (card: Card, energy: string | null) =>
    card.kind === 'energy' && (energy === null || (card.basic && card.provides === energy))
  const groups = [...builtInGroups(entries), ...custom]
  const isStadium = (id: string) => {
    const card = entries.find((e) => e.card.id === id)?.card
    return card?.kind === 'trainer' && card.trainer === 'Stadium'
  }
  return {
    options: cardOptions(entries, groups),
    groups,
    pokemon,
    energyTypes,
    copies: (ids) => copiesIn(entries, ids),
    energyCards: (energy) =>
      entries.reduce((n, e) => n + (provides(e.card, energy) ? e.count : 0), 0),
    stadiums: (ids) => ids.size > 0 && [...ids].every(isStadium),
  }
}

/** A new row of a part, with its first choices. */
export function freshPart(part: GoalPart['part'], choices: PartChoices): GoalPart {
  const first = choices.pokemon.find((p) => p.attacks.length > 0) ?? choices.pokemon[0]
  switch (part) {
    case 'inHand':
      return { part, key: choices.options[0].key, atLeast: 1 }
    case 'inPlay':
      return { part, key: choices.options[0].key, atLeast: 1, where: 'inPlay' }
    case 'canAttack':
      return { part, pokemon: first?.name ?? '', attack: first?.attacks[0] ?? '' }
    case 'energyAttached':
      return { part, atLeast: 1, energy: null, pokemon: choices.pokemon[0]?.name ?? '' }
  }
}

const clamp = (n: number, max: number) => Math.max(1, Math.min(n, max))

/** A row against the cards a player can name now: a card, Pokémon or attack no longer
 *  offered falls back to the first one, and counts are clamped to what the deck holds. */
export function resolvePart(p: GoalPart, choices: PartChoices): ResolvedPart {
  switch (p.part) {
    case 'inHand': {
      const option = choices.options.find((o) => o.key === p.key) ?? choices.options[0]
      return { part: 'inHand', option, atLeast: clamp(p.atLeast, choices.copies(option.ids)) }
    }
    case 'inPlay': {
      const option = choices.options.find((o) => o.key === p.key) ?? choices.options[0]
      const atLeast = clamp(p.atLeast, choices.copies(option.ids))
      const where = choices.stadiums(option.ids) ? 'inPlay' : p.where
      return { part: 'inPlay', option, atLeast, where }
    }
    case 'canAttack': {
      const able = choices.pokemon.filter((x) => x.attacks.length > 0)
      const pokemon = able.find((x) => x.name === p.pokemon) ?? able[0]
      if (!pokemon) return p
      const attack = pokemon.attacks.includes(p.attack) ? p.attack : pokemon.attacks[0]
      return { part: 'canAttack', pokemon: pokemon.name, attack }
    }
    case 'energyAttached': {
      const pokemon = choices.pokemon.some((x) => x.name === p.pokemon)
        ? p.pokemon
        : (choices.pokemon[0]?.name ?? p.pokemon)
      const energy = p.energy === null || choices.energyTypes.includes(p.energy) ? p.energy : null
      const atLeast = clamp(p.atLeast, choices.energyCards(energy))
      return { part: 'energyAttached', atLeast, energy, pokemon }
    }
  }
}

/** Stored rows against the cards a player can name at its node. */
export function resolveStored(
  entries: DeckEntry[],
  rows: GoalPart[][],
  groups: readonly StudyGroup[] = [],
): ResolvedPart[][] {
  const choices = partChoices(entries, namedGroups(entries, groups))
  return rows.map((row) => row.map((p) => resolvePart(p, choices)))
}

/** The solver's goal for the rows: a card or group as every print of its cards. */
export function goalOf(db: CardDb, parts: ResolvedPart[][]): Goal {
  const cards = (option: CardOption) => ({
    names: [],
    prints: [...option.ids].flatMap((id) => db.card(id)?.prints ?? [id]),
  })
  const one = (p: ResolvedPart): Goal => {
    switch (p.part) {
      case 'inHand':
        return { part: 'inHand', cards: cards(p.option), atLeast: p.atLeast }
      case 'inPlay':
        return { part: 'inPlay', cards: cards(p.option), atLeast: p.atLeast, place: p.where }
      case 'canAttack':
        return { part: 'canAttack', pokemon: p.pokemon, attack: p.attack }
      case 'energyAttached':
        return { part: 'energyAttached', pokemon: p.pokemon, energy: p.energy, atLeast: p.atLeast }
    }
  }
  const any = (part: ResolvedPart[]): Goal =>
    part.length === 1 ? one(part[0]) : { part: 'or', parts: part.map(one) }
  return parts.length === 1 ? any(parts[0]) : { part: 'and', parts: parts.map(any) }
}

const WHERE_WORDS: Record<InPlayWhere, string> = {
  inPlay: 'in play',
  active: 'Active',
  bench: 'on the Bench',
}

/** One row in words: "at least 1 Rare Candy in hand", "Dragapult ex can attack with Phantom
 *  Dive", "at least 2 Fire Energy on Dragapult ex". */
function partWords(p: ResolvedPart): string {
  switch (p.part) {
    case 'inHand':
      return `at least ${p.atLeast} ${p.option.label} in hand`
    case 'inPlay':
      return `at least ${p.atLeast} ${p.option.label} ${WHERE_WORDS[p.where]}`
    case 'canAttack':
      return `${p.pokemon} can attack with ${p.attack}`
    case 'energyAttached':
      return `at least ${p.atLeast} ${p.energy === null ? '' : `${p.energy} `}Energy on ${p.pokemon}`
  }
}

/** "At least 1 Rare Candy in hand", "(At least 1 A in hand or at least 2 B in hand) and …". */
export function goalWords(parts: ResolvedPart[][]): string {
  const text = parts
    .map((part) => {
      const any = part.map(partWords).join(' or ')
      return part.length > 1 && parts.length > 1 ? `(${any})` : any
    })
    .join(' and ')
  return text.charAt(0).toUpperCase() + text.slice(1)
}

/** The cards a player's goals can name: their decklist, or else the cards of theirs the
 *  record shows. In the site's card order. */
export function playerEntries(
  db: CardDb,
  record: GameRecord,
  state: State,
  player: number,
): DeckEntry[] {
  const counts = new Map<string, DeckEntry>()
  const add = (print: string, count: number) => {
    const card = db.cardOfPrint(print)
    if (!card) return
    const entry = counts.get(card.id) ?? { card, count: 0 }
    entry.count += count
    counts.set(card.id, entry)
  }
  const decklist = record.players[player].decklist
  if (decklist) for (const [print, count] of decklist) add(print, count)
  else
    for (const info of Object.values(state.cards))
      if (info.owner === player && info.card) add(info.card, 1)
  return sortEntries([...counts.values()], db)
}

/** Resolved rows as the Study keeps them. */
export function storedRows(parts: ResolvedPart[][]): GoalPart[][] {
  return parts.map((part) =>
    part.map((p): GoalPart => {
      switch (p.part) {
        case 'inHand':
          return { part: 'inHand', key: p.option.key, atLeast: p.atLeast }
        case 'inPlay':
          return { part: 'inPlay', key: p.option.key, atLeast: p.atLeast, where: p.where }
        default:
          return p
      }
    }),
  )
}

/** A stored goal in words without the node's cards (for links to goals elsewhere): cards
 *  by name, so two prints of one name read alike; groups by their names. */
export function storedWords(
  db: CardDb,
  rows: GoalPart[][],
  groups: readonly StudyGroup[] = [],
): string {
  const option = (key: string): CardOption => {
    const id = key.replace(/^card:/, '')
    const label =
      groups.find((g) => g.key === key)?.name ??
      BUILT_IN_GROUPS.find((g) => g.key === key)?.name ??
      db.card(id)?.name ??
      id
    return { key, label, ids: new Set([id]) }
  }
  return goalWords(
    rows.map((row) =>
      row.map((p): ResolvedPart => {
        switch (p.part) {
          case 'inHand':
            return { part: 'inHand', option: option(p.key), atLeast: p.atLeast }
          case 'inPlay':
            return { part: 'inPlay', option: option(p.key), atLeast: p.atLeast, where: p.where }
          default:
            return p
        }
      }),
    ),
  )
}
