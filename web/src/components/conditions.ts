import type { CardOption } from './cardOptions.ts'

/** At least `atLeast` of a card or group (a `CardSelect` key). */
export interface Condition {
  key: string
  atLeast: number
}

/** Rows of conditions: every part must hold; within a part, any one alternative is enough
 *  (`(A or B) and C`). */
export type Conditions = Condition[][]

export interface Resolved {
  option: CardOption
  atLeast: number
}

/** The conditions against the deck as it is now: a card no longer offered falls back to the
 *  first one, and counts are clamped to `maxAtLeast`. */
export function resolveConditions(
  parts: Conditions,
  options: CardOption[],
  maxAtLeast: (ids: ReadonlySet<string>) => number,
): Resolved[][] {
  return parts.map((part) =>
    part.map((c) => {
      const option = options.find((o) => o.key === c.key) ?? options[0]
      return { option, atLeast: Math.max(1, Math.min(c.atLeast, maxAtLeast(option.ids))) }
    }),
  )
}
