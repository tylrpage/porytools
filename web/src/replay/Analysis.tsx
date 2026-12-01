// The Analysis tab (docs/replay-viewer.md, "The Analysis tab" to "A result"): this node's
// goals, each a card with its run's state or result, and the goal builder.
import { useEffect, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import { isUnsupported } from '../cards/support.ts'
import { cardOptions } from '../components/cardOptions.ts'
import ConditionRows from '../components/ConditionRows.tsx'
import { resolveConditions, type Conditions, type Resolved } from '../components/conditions.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { wholePercent } from '../odds/format.ts'
import { builtInGroups, copiesIn } from '../odds/groups.ts'
import Dialog from './Dialog.tsx'
import { builderRows } from './goals.ts'
import { NoteEditor, NoteView } from './NoteBox.tsx'
import type { StudyGoal } from './study.ts'
import type { GoalRun } from './useGoalRuns.ts'

/** Where analysis stands at the node shown. */
export type AnalysisPlace =
  | { kind: 'turn'; entries: DeckEntry[]; onFind(parts: Resolved[][]): void }
  | { kind: 'notYourTurn'; jump: { label: string; go(): void } | null }
  | { kind: 'notMainLine' }

/** A goal at the node shown, with its words and its run (none until the node is reached
 *  with the goal runnable). */
export interface GoalView {
  goal: StudyGoal
  words: string
  run: GoalRun | undefined
}

/** A goal elsewhere in the Study, as a jump link. */
export interface OtherGoal {
  goal: StudyGoal
  label: string
}

export default function Analysis({
  place,
  goals,
  others,
  supportDb,
  onCancel,
  onRerun,
  onEdit,
  onDelete,
  onNote,
  onJump,
}: {
  place: AnalysisPlace
  /** This node's goals. */
  goals: GoalView[]
  /** The Study's goals at other nodes. */
  others: OtherGoal[]
  /** The card data with support and review, once loaded. */
  supportDb: CardDb | null
  onCancel(id: number): void
  onRerun(id: number): void
  /** Find odds on an edited goal: replaces it in place and reruns. */
  onEdit(id: number, parts: Resolved[][]): void
  onDelete(id: number): void
  onNote(id: number, text: string | null): void
  onJump(node: StudyGoal['node']): void
}) {
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState<number | null>(null)
  const [noting, setNoting] = useState<number | null>(null)
  const [deleting, setDeleting] = useState<GoalView | null>(null)
  const moreGoals = others.length > 0 && (
    <section className="more-goals" aria-label="More goals in this Study">
      <p className="muted small">
        {others.length} more {plural(others.length, 'goal', 'goals')} in this Study
      </p>
      <ul>
        {others.map(({ goal, label }) => (
          <li key={goal.id}>
            <button type="button" className="link" onClick={() => onJump(goal.node)}>
              {label}
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
  if (place.kind === 'notMainLine')
    return (
      <div className="analysis">
        <p>Goals are kept on the main line.</p>
        {moreGoals}
      </div>
    )
  if (place.kind === 'notYourTurn')
    return (
      <div className="analysis">
        <p>Analysis runs on your turns.</p>
        {place.jump && (
          <button type="button" onClick={place.jump.go}>
            {place.jump.label}
          </button>
        )}
        {moreGoals}
      </div>
    )
  const building = adding || goals.length === 0
  return (
    <div className="analysis">
      {goals.length === 0 && <p>Ask how likely you were to reach a goal from here, and how.</p>}
      {goals.map((view) => {
        const id = view.goal.id
        return (
          <GoalCard
            key={id}
            view={view}
            supportDb={supportDb}
            entries={place.entries}
            editing={editing === id}
            noting={noting === id}
            onCancel={() => onCancel(id)}
            onRerun={() => onRerun(id)}
            onEdit={() => setEditing(id)}
            onEdited={(parts) => {
              setEditing(null)
              onEdit(id, parts)
            }}
            onEditCancel={() => setEditing(null)}
            onDelete={() => (view.goal.note ? setDeleting(view) : onDelete(id))}
            onNoting={(on) => setNoting(on ? id : null)}
            onNote={(text) => {
              setNoting(null)
              onNote(id, text)
            }}
          />
        )
      })}
      {building ? (
        <GoalBuilder
          entries={place.entries}
          onFind={(parts) => {
            setAdding(false)
            place.onFind(parts)
          }}
          onCancel={goals.length > 0 ? () => setAdding(false) : undefined}
        />
      ) : (
        <button type="button" onClick={() => setAdding(true)}>
          Add a goal
        </button>
      )}
      {moreGoals}
      {deleting && (
        <Dialog label="Delete goal" className="confirm" onClose={() => setDeleting(null)}>
          <h2>Delete this goal?</h2>
          <p>Its note goes with it.</p>
          <div className="paste-actions">
            <button type="button" onClick={() => setDeleting(null)}>
              Cancel
            </button>
            <button
              type="button"
              className="primary"
              onClick={() => {
                onDelete(deleting.goal.id)
                setDeleting(null)
              }}
            >
              Delete
            </button>
          </div>
        </Dialog>
      )}
    </div>
  )
}

/** The odds page's condition rows, with only the In hand part and the This turn horizon. */
function GoalBuilder({
  entries,
  initial,
  onFind,
  onCancel,
}: {
  entries: DeckEntry[]
  /** The rows to reopen (Edit); a new goal starts with one row. */
  initial?: Conditions
  onFind(parts: Resolved[][]): void
  onCancel?: () => void
}) {
  const groups = builtInGroups(entries)
  const options = cardOptions(entries, groups)
  const [parts, setParts] = useState<Conditions>(
    () => initial ?? [[{ key: options[0].key, atLeast: 1 }]],
  )
  const maxAtLeast = (ids: ReadonlySet<string>) => copiesIn(entries, ids)
  return (
    <form
      className="question goal-builder"
      aria-label={initial ? 'Edit goal' : 'New goal'}
      onSubmit={(e) => {
        e.preventDefault()
        onFind(resolveConditions(parts, options, maxAtLeast))
      }}
    >
      <ConditionRows
        entries={entries}
        groups={groups}
        parts={parts}
        onChange={setParts}
        maxAtLeast={maxAtLeast}
        after="in hand"
      />
      <div className="condition">
        <select aria-label="By when" defaultValue="thisTurn">
          <option value="thisTurn">This turn</option>
        </select>
      </div>
      <div className="goal-actions">
        {onCancel && (
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
        )}
        <button type="submit" className="primary">
          Find odds
        </button>
      </div>
    </form>
  )
}

/** Seconds since `since`, ticking once a second. */
function useSeconds(since: number): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  return Math.max(0, Math.floor((now - since) / 1000))
}

function Running({ since, onCancel }: { since: number; onCancel(): void }) {
  const seconds = useSeconds(since)
  return (
    <p className="goal-status">
      Finding odds… <span className="muted">{seconds}s</span>{' '}
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </p>
  )
}

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many)

function GoalCard({
  view,
  supportDb,
  entries,
  editing,
  noting,
  onCancel,
  onRerun,
  onEdit,
  onEdited,
  onEditCancel,
  onDelete,
  onNoting,
  onNote,
}: {
  view: GoalView
  supportDb: CardDb | null
  entries: DeckEntry[]
  editing: boolean
  noting: boolean
  onCancel(): void
  onRerun(): void
  onEdit(): void
  onEdited(parts: Resolved[][]): void
  onEditCancel(): void
  onDelete(): void
  onNoting(on: boolean): void
  onNote(text: string | null): void
}) {
  const { goal, words, run } = view
  const status = run?.status ?? { kind: 'waiting' as const }
  if (editing)
    return (
      <article className="goal-card" aria-label={words}>
        <GoalBuilder
          entries={entries}
          initial={builderRows(goal.rows)}
          onFind={onEdited}
          onCancel={onEditCancel}
        />
      </article>
    )
  return (
    <article className="goal-card" aria-label={words}>
      <p className="goal-words">{words}</p>
      <p className="muted small">This turn</p>
      {status.kind === 'waiting' && <p className="goal-status muted">Waiting</p>}
      {status.kind === 'running' && <Running since={status.since} onCancel={onCancel} />}
      {status.kind === 'cancelled' && (
        <p className="goal-status">
          <span className="muted">Cancelled</span>{' '}
          <button type="button" onClick={onRerun}>
            Find odds
          </button>
        </p>
      )}
      {status.kind === 'failed' && (
        <p className="goal-status problem error">Couldn&apos;t find the odds: {status.message}</p>
      )}
      {status.kind === 'done' && status.odds.kind === 'alreadyTrue' && (
        <p className="goal-status">Already true here</p>
      )}
      {status.kind === 'done' && status.odds.kind === 'odds' && run && (
        <>
          <p className="goal-odds">{wholePercent(status.odds.odds)}</p>
          <SupportLines cards={run.cards} supportDb={supportDb} />
          {run.unnamedPrizes > 0 && (
            <p className="muted small">
              Includes {run.unnamedPrizes} {plural(run.unnamedPrizes, 'prize', 'prizes')} the log
              doesn&apos;t name: the odds count them as in your deck.
            </p>
          )}
        </>
      )}
      {noting ? (
        <NoteEditor initial={goal.note ?? ''} onSave={onNote} onCancel={() => onNoting(false)} />
      ) : goal.note ? (
        <NoteView text={goal.note} onEdit={() => onNoting(true)} onDelete={() => onNote(null)} />
      ) : null}
      <div className="goal-actions">
        <button type="button" onClick={onEdit}>
          Edit
        </button>
        <button type="button" onClick={onDelete}>
          Delete
        </button>
        {!goal.note && !noting && (
          <button type="button" onClick={() => onNoting(true)}>
            Add note
          </button>
        )}
      </div>
    </article>
  )
}

/** "Unsupported cards (treated as blank): …" and "3 cards aren't reviewed yet". */
function SupportLines({ cards, supportDb }: { cards: Card[]; supportDb: CardDb | null }) {
  if (!supportDb) return null
  const unsupported = cards.filter((c) => isUnsupported(supportDb, c.id))
  const drafts = cards.filter((c) => {
    const support = supportDb.support(c)
    return support !== undefined && 'review' in support && support.review === 'draft'
  }).length
  return (
    <>
      {unsupported.length > 0 && (
        <p className="muted small">
          Unsupported cards (treated as blank): {unsupported.map((c) => c.name).join(', ')}
        </p>
      )}
      {drafts > 0 && (
        <p className="muted small">
          {drafts} {plural(drafts, "card isn't", "cards aren't")} reviewed yet
        </p>
      )}
    </>
  )
}
