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
import type { GoalRun } from './useGoalRuns.ts'

/** Where analysis stands at the node shown. */
export type AnalysisPlace =
  | { kind: 'turn'; entries: DeckEntry[]; onFind(parts: Resolved[][]): void }
  | { kind: 'notYourTurn'; jump: { label: string; go(): void } | null }

export default function Analysis({
  place,
  runs,
  supportDb,
  onCancel,
  onRerun,
}: {
  place: AnalysisPlace
  /** This node's goals. */
  runs: GoalRun[]
  /** The card data with support and review, once loaded. */
  supportDb: CardDb | null
  onCancel(id: number): void
  onRerun(run: GoalRun): void
}) {
  const [adding, setAdding] = useState(false)
  if (place.kind === 'notYourTurn')
    return (
      <div className="analysis">
        <p>Analysis runs on your turns.</p>
        {place.jump && (
          <button type="button" onClick={place.jump.go}>
            {place.jump.label}
          </button>
        )}
      </div>
    )
  const building = adding || runs.length === 0
  return (
    <div className="analysis">
      {runs.length === 0 && <p>Ask how likely you were to reach a goal from here, and how.</p>}
      {runs.map((run) => (
        <GoalCard
          key={run.id}
          run={run}
          supportDb={supportDb}
          onCancel={() => onCancel(run.id)}
          onRerun={() => onRerun(run)}
        />
      ))}
      {building ? (
        <GoalBuilder
          entries={place.entries}
          onFind={(parts) => {
            setAdding(false)
            place.onFind(parts)
          }}
          onCancel={runs.length > 0 ? () => setAdding(false) : undefined}
        />
      ) : (
        <button type="button" onClick={() => setAdding(true)}>
          Add a goal
        </button>
      )}
    </div>
  )
}

/** The odds page's condition rows, with only the In hand part and the This turn horizon. */
function GoalBuilder({
  entries,
  onFind,
  onCancel,
}: {
  entries: DeckEntry[]
  onFind(parts: Resolved[][]): void
  onCancel?: () => void
}) {
  const groups = builtInGroups(entries)
  const options = cardOptions(entries, groups)
  const [parts, setParts] = useState<Conditions>(() => [[{ key: options[0].key, atLeast: 1 }]])
  const maxAtLeast = (ids: ReadonlySet<string>) => copiesIn(entries, ids)
  return (
    <form
      className="question goal-builder"
      aria-label="New goal"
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
  run,
  supportDb,
  onCancel,
  onRerun,
}: {
  run: GoalRun
  supportDb: CardDb | null
  onCancel(): void
  onRerun(): void
}) {
  const { status } = run
  return (
    <article className="goal-card" aria-label={run.words}>
      <p className="goal-words">{run.words}</p>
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
      {status.kind === 'done' && status.odds.kind === 'odds' && (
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
