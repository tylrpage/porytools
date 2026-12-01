import type { DeckEntry } from '../deck/parse.ts'
import type { NamedGroup } from '../odds/groups.ts'
import CardSelect from './CardSelect.tsx'
import { cardOptions } from './cardOptions.ts'
import { resolveConditions, type Condition, type Conditions } from './conditions.ts'

/**
 * The condition rows the odds page and the goal builder share: "At least [n] [card or group]",
 * "or at least" within a part and "and at least" between parts, with buttons to add and
 * remove rows. `after` follows each row's card ("in hand").
 */
export default function ConditionRows({
  entries,
  groups,
  parts,
  onChange,
  maxAtLeast,
  after,
}: {
  entries: DeckEntry[]
  groups: NamedGroup[]
  parts: Conditions
  onChange(parts: Conditions): void
  maxAtLeast(ids: ReadonlySet<string>): number
  after?: string
}) {
  const options = cardOptions(entries, groups)
  const fresh = (): Condition => ({ key: options[0].key, atLeast: 1 })
  const resolved = resolveConditions(parts, options, maxAtLeast)
  const conditionCount = parts.reduce((n, part) => n + part.length, 0)

  const update = (i: number, j: number, c: Condition) =>
    onChange(
      parts.map((part, pi) => (pi === i ? part.map((old, ci) => (ci === j ? c : old)) : part)),
    )
  const remove = (i: number, j: number) =>
    onChange(
      parts
        .map((part, pi) => (pi === i ? part.filter((_, ci) => ci !== j) : part))
        .filter((part) => part.length > 0),
    )
  const addAlternative = (i: number) =>
    onChange(parts.map((part, pi) => (pi === i ? [...part, fresh()] : part)))

  return (
    <>
      {resolved.map((part, i) => (
        <div key={i} className={part.length > 1 ? 'question-part alternatives' : 'question-part'}>
          {part.map((c, j) => (
            <div key={j} className="condition">
              <span>{j > 0 ? 'or at least' : i > 0 ? 'and at least' : 'At least'}</span>
              <select
                aria-label="How many"
                value={c.atLeast}
                onChange={(e) =>
                  update(i, j, { key: c.option.key, atLeast: Number(e.target.value) })
                }
              >
                {Array.from({ length: Math.max(1, maxAtLeast(c.option.ids)) }, (_, n) => (
                  <option key={n + 1}>{n + 1}</option>
                ))}
              </select>
              <CardSelect
                aria-label="Card or group"
                entries={entries}
                groups={groups}
                value={c.option.key}
                onChange={(key) => update(i, j, { key, atLeast: 1 })}
              />
              {after && <span>{after}</span>}
              {conditionCount > 1 && (
                <button type="button" aria-label="Remove condition" onClick={() => remove(i, j)}>
                  ×
                </button>
              )}
              {j === part.length - 1 && (
                <button type="button" onClick={() => addAlternative(i)}>
                  + or
                </button>
              )}
            </div>
          ))}
        </div>
      ))}
      <button type="button" onClick={() => onChange([...parts, [fresh()]])}>
        + And card or group
      </button>
    </>
  )
}
