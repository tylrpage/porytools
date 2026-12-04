import type { DeckEntry } from '../deck/parse.ts'
import CardSelect from '../components/CardSelect.tsx'
import type { NamedGroup } from '../odds/groups.ts'
import { freshPart, resolvePart, type PartChoices, type ResolvedPart } from './goals.ts'
import type { GoalPart, InPlayWhere } from './study.ts'

const PARTS: { part: GoalPart['part']; label: string }[] = [
  { part: 'inHand', label: 'In hand' },
  { part: 'inPlay', label: 'In play' },
  { part: 'canAttack', label: 'Can attack' },
  { part: 'energyAttached', label: 'Energy attached' },
]

/**
 * The goal builder's rows (docs/replay-viewer.md, The goal builder): each row starts with its
 * part and the rest follows it; "or" within a group, "and" between groups, as the odds page's
 * condition rows.
 */
export default function GoalRows({
  entries,
  choices,
  rows,
  onChange,
}: {
  entries: DeckEntry[]
  choices: PartChoices
  rows: GoalPart[][]
  onChange(rows: GoalPart[][]): void
}) {
  const groups = choices.groups
  const count = rows.reduce((n, row) => n + row.length, 0)
  // Only In hand is offered (M6a, docs/solver.md, "Scope"); a stored goal of another kind
  // keeps its kind while it's edited.
  const held = new Set(rows.flat().map((p) => p.part))
  const parts = PARTS.filter((p) => p.part === 'inHand' || held.has(p.part))
  const fresh = () => freshPart('inHand', choices)
  const update = (i: number, j: number, p: GoalPart) =>
    onChange(rows.map((row, ri) => (ri === i ? row.map((old, ci) => (ci === j ? p : old)) : row)))
  const remove = (i: number, j: number) =>
    onChange(
      rows
        .map((row, ri) => (ri === i ? row.filter((_, ci) => ci !== j) : row))
        .filter((row) => row.length > 0),
    )
  const addAlternative = (i: number) =>
    onChange(rows.map((row, ri) => (ri === i ? [...row, fresh()] : row)))

  return (
    <>
      {rows.map((row, i) => (
        <div key={i} className={row.length > 1 ? 'question-part alternatives' : 'question-part'}>
          {row.map((stored, j) => {
            const p = resolvePart(stored, choices)
            return (
              <div key={j} className="condition">
                {(i > 0 || j > 0) && <span>{j > 0 ? 'or' : 'and'}</span>}
                <select
                  aria-label="Part"
                  value={p.part}
                  onChange={(e) =>
                    update(i, j, freshPart(e.target.value as GoalPart['part'], choices))
                  }
                >
                  {parts.map((o) => (
                    <option key={o.part} value={o.part}>
                      {o.label}
                    </option>
                  ))}
                </select>
                <PartFields
                  part={p}
                  entries={entries}
                  groups={groups}
                  choices={choices}
                  onChange={(next) => update(i, j, next)}
                />
                {count > 1 && (
                  <button type="button" aria-label="Remove condition" onClick={() => remove(i, j)}>
                    ×
                  </button>
                )}
                {j === row.length - 1 && (
                  <button type="button" onClick={() => addAlternative(i)}>
                    + or
                  </button>
                )}
              </div>
            )
          })}
        </div>
      ))}
      <button type="button" onClick={() => onChange([...rows, [fresh()]])}>
        + And
      </button>
    </>
  )
}

/** "At least [n]": 1 up to `max`. */
function HowMany({
  value,
  max,
  onChange,
}: {
  value: number
  max: number
  onChange(n: number): void
}) {
  return (
    <>
      <span>at least</span>
      <select
        aria-label="How many"
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      >
        {Array.from({ length: Math.max(1, max) }, (_, n) => (
          <option key={n + 1}>{n + 1}</option>
        ))}
      </select>
    </>
  )
}

function PokemonSelect({
  names,
  value,
  onChange,
}: {
  names: string[]
  value: string
  onChange(name: string): void
}) {
  return (
    <select aria-label="Pokémon" value={value} onChange={(e) => onChange(e.target.value)}>
      {names.map((n) => (
        <option key={n}>{n}</option>
      ))}
    </select>
  )
}

function PartFields({
  part: p,
  entries,
  groups,
  choices,
  onChange,
}: {
  part: ResolvedPart
  entries: DeckEntry[]
  groups: NamedGroup[]
  choices: PartChoices
  onChange(p: GoalPart): void
}) {
  switch (p.part) {
    case 'inHand':
      return (
        <>
          <HowMany
            value={p.atLeast}
            max={choices.copies(p.option.ids)}
            onChange={(atLeast) => onChange({ part: 'inHand', key: p.option.key, atLeast })}
          />
          <CardSelect
            aria-label="Card or group"
            entries={entries}
            groups={groups}
            value={p.option.key}
            onChange={(key) => onChange({ part: 'inHand', key, atLeast: 1 })}
          />
        </>
      )
    case 'inPlay':
      return (
        <>
          <HowMany
            value={p.atLeast}
            max={choices.copies(p.option.ids)}
            onChange={(atLeast) => onChange({ ...stored(p), atLeast })}
          />
          <CardSelect
            aria-label="Card or group"
            entries={entries}
            groups={groups}
            value={p.option.key}
            onChange={(key) => onChange({ part: 'inPlay', key, atLeast: 1, where: p.where })}
          />
          {/* A Stadium is in play only. */}
          {!choices.stadiums(p.option.ids) && (
            <select
              aria-label="Where"
              value={p.where}
              onChange={(e) => onChange({ ...stored(p), where: e.target.value as InPlayWhere })}
            >
              <option value="inPlay">In play</option>
              <option value="active">Active</option>
              <option value="bench">On the Bench</option>
            </select>
          )}
        </>
      )
    case 'canAttack': {
      const able = choices.pokemon.filter((x) => x.attacks.length > 0)
      const attacks = able.find((x) => x.name === p.pokemon)?.attacks ?? []
      return (
        <>
          <PokemonSelect
            names={able.map((x) => x.name)}
            value={p.pokemon}
            onChange={(pokemon) =>
              onChange({
                part: 'canAttack',
                pokemon,
                attack: able.find((x) => x.name === pokemon)?.attacks[0] ?? '',
              })
            }
          />
          <select
            aria-label="Attack"
            value={p.attack}
            onChange={(e) => onChange({ ...p, attack: e.target.value })}
          >
            {attacks.map((a) => (
              <option key={a}>{a}</option>
            ))}
          </select>
        </>
      )
    }
    case 'energyAttached':
      return (
        <>
          <HowMany
            value={p.atLeast}
            max={choices.energyCards(p.energy)}
            onChange={(atLeast) => onChange({ ...p, atLeast })}
          />
          <select
            aria-label="Energy type"
            value={p.energy ?? ''}
            onChange={(e) => onChange({ ...p, energy: e.target.value || null })}
          >
            <option value="">Any</option>
            {choices.energyTypes.map((t) => (
              <option key={t}>{t}</option>
            ))}
          </select>
          <span>Energy on</span>
          <PokemonSelect
            names={choices.pokemon.map((x) => x.name)}
            value={p.pokemon}
            onChange={(pokemon) => onChange({ ...p, pokemon })}
          />
        </>
      )
  }
}

/** An In play row as stored. */
function stored(
  p: Extract<ResolvedPart, { part: 'inPlay' }>,
): Extract<GoalPart, { part: 'inPlay' }> {
  return { part: 'inPlay', key: p.option.key, atLeast: p.atLeast, where: p.where }
}
