import type { DeckEntry } from '../deck/parse.ts'
import type { NamedGroup } from '../odds/groups.ts'
import CardName from './CardName.tsx'
import { cardLabeler } from './cardOptions.ts'

/** One custom group: its name and a checkbox per card of the deck. The odds page and the goal
 *  builder share it. */
export default function GroupEditor({
  entries,
  group: g,
  onChange,
  onRemove,
}: {
  entries: DeckEntry[]
  group: NamedGroup
  onChange(group: NamedGroup): void
  onRemove(): void
}) {
  const label = cardLabeler(entries)
  return (
    <fieldset className="group-editor">
      <legend>
        <input
          aria-label="Group name"
          value={g.name}
          onChange={(e) => onChange({ ...g, name: e.target.value })}
        />
        <button type="button" onClick={onRemove}>
          Remove
        </button>
      </legend>
      <div className="group-cards">
        {entries.map((e) => (
          <label key={e.card.id}>
            <input
              type="checkbox"
              checked={g.ids.has(e.card.id)}
              onChange={(ev) => {
                const ids = new Set(g.ids)
                if (ev.target.checked) ids.add(e.card.id)
                else ids.delete(e.card.id)
                onChange({ ...g, ids })
              }}
            />{' '}
            {e.count} {/* The name opens the preview; the checkbox and count toggle the card. */}
            <CardName card={e.card} label={label(e.card)} />
          </label>
        ))}
      </div>
    </fieldset>
  )
}
