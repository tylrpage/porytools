// The Analysis tab (docs/replay-viewer.md, "The Analysis tab" to "A result"): this node's
// goals, each a card with its run's state or result, and the goal builder.
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import CardName from '../components/CardName.tsx'
import type { CardOption } from '../components/cardOptions.ts'
import type { NoWay } from '../game/types/NoWay'
import type { Out } from '../game/types/Out'
import type { Outs } from '../game/types/Outs'
import type { Skip } from '../game/types/Skip'
import type { SolverReport } from '../game/types/SolverReport'
import type { Thinning } from '../game/types/Thinning'
import type { TooBigReport } from '../game/types/TooBigReport'
import { isUnsupported } from '../cards/support.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { wholePercent } from '../odds/format.ts'
import Dialog from './Dialog.tsx'
import GroupEditor from '../components/GroupEditor.tsx'
import { newGroup, type NamedGroup } from '../odds/groups.ts'
import {
  freshPart,
  namedGroups,
  partChoices,
  resolvePart,
  studyGroups,
  type ResolvedPart,
} from './goals.ts'
import GoalRows from './GoalRows.tsx'
import { NoteEditor, NoteView } from './NoteBox.tsx'
import {
  thinningOf,
  type GoalGoing,
  type GoalHorizon,
  type GoalPart,
  type InPlayWhere,
  type StudyGoal,
  type StudyGroup,
} from './study.ts'
import { timeLeft } from './timeLeft.ts'
import type { GoalRun, RunStatus } from './useGoalRuns.ts'
import type { Solver } from '../game/solver.ts'
import type { LineShown } from './lineTree.ts'
import LineTreeView, { type TreePicks } from './LineTreeView.tsx'
import { feedbackJson } from './feedback.ts'
import { lineSentences, picksOdds } from './lineTree.ts'

/** What the goal cards' line trees need: their picks (kept by the page, so a phone's sheet
 *  reopens where it was), and the line on the board. */
export interface TreeLines {
  solver: Solver
  picks(goal: number): TreePicks
  pick(goal: number, key: string, value: number): void
  shown: LineShown | null
  onShow(line: LineShown): void
}

/** What "Report issue" needs of the node shown. */
export interface FeedbackContext {
  node: StudyGoal['node']
  /** The player's turn as the UI says it ("Your turn 4"). */
  turn: string
  /** The card-support data version. */
  cardSupport: string
  /** The Study's code, worked out when the player copies. */
  study(): string
}

/** A goal's horizon and, for a setup goal at node 0, going first or second. */
export interface GoalWhen {
  horizon: GoalHorizon
  going?: GoalGoing
}

/** At a setup node: whether the player went first or second, as the record says (null: it
 *  doesn't, and the builder asks per goal). */
export interface SetupPlace {
  going: GoalGoing | null
}

/** Where analysis stands at the node shown. */
export type AnalysisPlace =
  | {
      kind: 'turn'
      entries: DeckEntry[]
      /** At node 0 or an import's setup node; null in a turn. */
      setup: SetupPlace | null
      onFind(parts: ResolvedPart[][], groups: StudyGroup[], when: GoalWhen): void
    }
  | { kind: 'notYourTurn'; jump: { label: string; go(): void } | null }
  | { kind: 'notMainLine' }

/** A goal at the node shown, with its words and its run (none until the node is reached
 *  with the goal runnable). */
export interface GoalView {
  goal: StudyGoal
  words: string
  /** Whether this version can answer it (`isAvailable`); if not, it has no run. */
  available: boolean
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
  onThinning,
  onDelete,
  onNote,
  onJump,
  lines,
  feedback,
  scroll,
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
  onEdit(id: number, parts: ResolvedPart[][], groups: StudyGroup[], when: GoalWhen): void
  /** Sets a goal's thinning level and reruns it. */
  onThinning(id: number, thinning: Thinning): void
  onDelete(id: number): void
  onNote(id: number, text: string | null): void
  onJump(node: StudyGoal['node']): void
  lines: TreeLines
  feedback: FeedbackContext
  /** Where the tab was scrolled to, kept by the page (a phone's sheet reopens there). */
  scroll?: { top(): number; onScroll(top: number): void }
}) {
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (box.current && scroll) box.current.scrollTop = scroll.top()
    // Only when the tab opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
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
    <div
      className="analysis"
      ref={box}
      onScroll={scroll && ((e) => scroll.onScroll(e.currentTarget.scrollTop))}
    >
      {goals.length === 0 && <p>Ask how likely you were to reach a goal from here, and how.</p>}
      {goals.map((view) => {
        const id = view.goal.id
        return (
          <GoalCard
            key={id}
            view={view}
            supportDb={supportDb}
            entries={place.entries}
            setup={place.setup}
            editing={editing === id}
            noting={noting === id}
            lines={lines}
            feedback={feedback}
            onCancel={() => onCancel(id)}
            onRerun={() => onRerun(id)}
            onEdit={() => setEditing(id)}
            onEdited={(parts, groups, when) => {
              setEditing(null)
              onEdit(id, parts, groups, when)
            }}
            onEditCancel={() => setEditing(null)}
            onThinning={(thinning) => onThinning(id, thinning)}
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
          setup={place.setup}
          onFind={(parts, groups, when) => {
            setAdding(false)
            place.onFind(parts, groups, when)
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

/** The goal builder: the odds page's form of rows, each row a goal part, and the horizon. */
function GoalBuilder({
  entries,
  setup,
  initial,
  onFind,
  onCancel,
}: {
  entries: DeckEntry[]
  setup: SetupPlace | null
  /** The rows to reopen (Edit); a new goal starts with one row. */
  initial?: StudyGoal
  onFind(parts: ResolvedPart[][], groups: StudyGroup[], when: GoalWhen): void
  onCancel?: () => void
}) {
  // Next turn is shelved (owner, 2026-12-01): in a turn the builder offers no horizon, but a
  // stored Next turn goal keeps its horizon when edited. The setup's horizons stay.
  const [horizon, setHorizon] = useState<GoalHorizon>(
    initial?.horizon ?? (setup ? 'yourTurn1' : 'thisTurn'),
  )
  const [going, setGoing] = useState<GoalGoing>(initial?.going ?? 'first')
  // Going first or second is asked only where the record doesn't say.
  const asksGoing = setup !== null && setup.going === null
  const when: GoalWhen = asksGoing ? { horizon, going } : { horizon }
  const [groups, setGroups] = useState<NamedGroup[]>(() =>
    namedGroups(entries, initial?.groups ?? []),
  )
  const choices = partChoices(entries, groups)
  const [rows, setRows] = useState<GoalPart[][]>(
    () => initial?.rows ?? [[freshPart('inHand', choices)]],
  )
  return (
    <form
      className="question goal-builder"
      aria-label={initial ? 'Edit goal' : 'New goal'}
      onSubmit={(e) => {
        e.preventDefault()
        onFind(
          rows.map((row) => row.map((p) => resolvePart(p, choices))),
          studyGroups(groups),
          when,
        )
      }}
    >
      <GoalRows entries={entries} choices={choices} rows={rows} onChange={setRows} />
      {groups.map((g, i) => (
        <GroupEditor
          key={g.key}
          entries={entries}
          group={g}
          onChange={(group) => setGroups(groups.map((old, j) => (j === i ? group : old)))}
          onRemove={() => setGroups(groups.filter((_, j) => j !== i))}
        />
      ))}
      <button type="button" onClick={() => setGroups([...groups, newGroup(groups)])}>
        New group
      </button>
      {setup && (
        <div className="condition">
          <select
            aria-label="By when"
            value={horizon}
            onChange={(e) => setHorizon(e.target.value as GoalHorizon)}
          >
            <option value="yourTurn1">By your turn 1</option>
            <option value="yourTurn2">By your turn 2</option>
          </select>
          {asksGoing && (
            <select
              aria-label="Going"
              value={going}
              onChange={(e) => setGoing(e.target.value as GoalGoing)}
            >
              <option value="first">Going first</option>
              <option value="second">Going second</option>
            </select>
          )}
        </div>
      )}
      <HorizonLine when={{ horizon, going: asksGoing ? going : (setup?.going ?? undefined) }} />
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

/** The small line under a horizon with an opponent's turn before its end: the passive
 *  opponent plays it. */
function HorizonLine({ when }: { when: GoalWhen }) {
  const { horizon, going } = when
  const theirTurnFirst =
    horizon === 'nextTurn' ||
    horizon === 'yourTurn2' ||
    (horizon === 'yourTurn1' && going === 'second')
  if (!theirTurnFirst) return null
  return <p className="muted small">If your opponent does nothing on their turn</p>
}

/** A goal's horizon in words: "Next turn", "By your turn 2, going second". */
function horizonWords({ horizon, going }: GoalWhen): string {
  switch (horizon) {
    case 'thisTurn':
      return 'This turn'
    case 'nextTurn':
      return 'Next turn'
    default: {
      const by = horizon === 'yourTurn1' ? 'By your turn 1' : 'By your turn 2'
      return going ? `${by}, going ${going}` : by
    }
  }
}

/** The time now, ticking once a second. */
function useNow(): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  return now
}

/** A goal running: the seconds so far, the estimated time left once it means something
 *  (`timeLeft.ts`), and Cancel. */
function Running({
  status,
  onCancel,
}: {
  status: Extract<RunStatus, { kind: 'running' }>
  onCancel(): void
}) {
  const now = useNow()
  const seconds = Math.max(0, Math.floor((now - status.since) / 1000))
  const left = timeLeft(status.since, status.share, now)
  return (
    <p className="goal-status">
      Finding odds… <span className="muted">{seconds}s</span>{' '}
      {left && <span className="muted time-left">· {left}</span>}{' '}
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </p>
  )
}

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many)

const PLACE_WORDS: Record<InPlayWhere, string> = {
  inPlay: 'into play',
  active: 'into the Active Spot',
  bench: 'onto the Bench',
}

/** A piece of the goal, as a 0% answer's line names it ("2 more Energy onto Mega Lucario ex",
 *  "Solrock into your hand", "2 more Dreepy into play", "3 Basic Pokémon onto the Bench").
 *  An In play or In hand piece is worded as the goal words its part (`parts`, flattened in the
 *  goal's order): a group by its name, the place where the part wants it. */
function pieceWords({ name, part, piece }: NoWay, parts: ResolvedPart[]): string {
  const goalPart = parts[part]
  const count = (n: number) => (n === 1 ? '' : `${n} `)
  switch (piece.piece) {
    case 'inPlay': {
      const of = goalPart?.part === 'inPlay' ? goalPart : undefined
      const where = PLACE_WORDS[of?.where ?? 'inPlay']
      const number = piece.more ? `${piece.count} more ` : count(piece.count)
      return `${number}${of ? optionName(of.option, name) : name} ${where}`
    }
    case 'active':
      return `${name} into the Active Spot`
    case 'energy':
      return `${piece.units} more Energy onto ${name}`
    case 'inHand': {
      const of = goalPart?.part === 'inHand' ? goalPart : undefined
      return `${count(piece.count)}${of ? optionName(of.option, name) : name} into your hand`
    }
  }
}

/** A goal part's card or group: a group by its name, one card as the solver names it. */
const optionName = (option: CardOption, name: string) =>
  option.key.startsWith('card:') ? name : option.label

/** Why a 0% answer has no way left: the piece with no way ("No way to get 2 more Energy onto
 *  Mega Lucario ex this turn"), or the pieces that compete, each with a way alone ("No way to
 *  get all of these this turn: 1 more Energy onto Mega Lucario ex, 1 more Energy onto Riolu.").
 *  None for a 0% with a way left. `parts` are the goal's, as the run's goal was made. */
function NoWayLine({ noWay, parts }: { noWay?: NoWay[]; parts: ResolvedPart[][] }) {
  if (!noWay?.length) return null
  const flat = parts.flat()
  const words = (p: NoWay) => pieceWords(p, flat)
  if (noWay.length === 1)
    return <p className="goal-no-way">{`No way to get ${words(noWay[0])} this turn`}</p>
  return (
    <p className="goal-no-way">
      {`No way to get all of these this turn: ${noWay.map(words).join(', ')}.`}
    </p>
  )
}

function GoalCard({
  view,
  supportDb,
  entries,
  setup,
  editing,
  noting,
  lines,
  feedback,
  onCancel,
  onRerun,
  onEdit,
  onEdited,
  onEditCancel,
  onThinning,
  onDelete,
  onNoting,
  onNote,
}: {
  view: GoalView
  supportDb: CardDb | null
  entries: DeckEntry[]
  setup: SetupPlace | null
  editing: boolean
  noting: boolean
  lines: TreeLines
  feedback: FeedbackContext
  onCancel(): void
  onRerun(): void
  onEdit(): void
  onEdited(parts: ResolvedPart[][], groups: StudyGroup[], when: GoalWhen): void
  onEditCancel(): void
  onThinning(thinning: Thinning): void
  onDelete(): void
  onNoting(on: boolean): void
  onNote(text: string | null): void
}) {
  const { goal, words, run, available } = view
  const when: GoalWhen = { horizon: goal.horizon, going: goal.going ?? setup?.going ?? undefined }
  const status = run?.status ?? { kind: 'waiting' as const }
  if (editing)
    return (
      <article className="goal-card" aria-label={words}>
        <GoalBuilder
          entries={entries}
          setup={setup}
          initial={goal}
          onFind={onEdited}
          onCancel={onEditCancel}
        />
      </article>
    )
  return (
    <article className="goal-card" aria-label={words}>
      <p className="goal-words">{words}</p>
      <p className="muted small">{horizonWords(when)}</p>
      <HorizonLine when={when} />
      {available && (
        <div className="condition">
          <select
            aria-label="Thinning"
            value={thinningOf(goal)}
            onChange={(e) => onThinning(e.target.value as Thinning)}
          >
            <option value="all">All thinning</option>
            <option value="noSearches">No thinning searches</option>
            <option value="none">No thinning</option>
          </select>
        </div>
      )}
      {(!available || status.kind === 'notAnsweredYet') && (
        <p className="goal-status muted">Not available yet</p>
      )}
      {available && status.kind === 'waiting' && <p className="goal-status muted">Waiting</p>}
      {status.kind === 'tooBig' && (
        <>
          <p className="goal-status">
            <span className="muted">Too big for now</span>
          </p>
          <TooBigLine report={status.solver?.tooBig} />
        </>
      )}
      {status.kind === 'running' && <Running status={status} onCancel={onCancel} />}
      {status.kind === 'cancelled' && (
        <p className="goal-status">
          <span className="muted">Cancelled</span>{' '}
          <button type="button" onClick={onRerun}>
            Find odds
          </button>
        </p>
      )}
      {status.kind === 'failed' && (
        <>
          <p className="goal-status problem error">Couldn&apos;t find the odds: {status.message}</p>
          <p>
            <CopyButton
              label="Copy error"
              className="link"
              text={() =>
                goalFeedback({
                  goal,
                  words: `${words}, ${lowerFirst(horizonWords(when))}`,
                  run,
                  feedback,
                  lines,
                  supportDb,
                  text: '',
                })
              }
            />
          </p>
        </>
      )}
      {status.kind === 'done' && status.answer.kind === 'alreadyTrue' && (
        <p className="goal-status">Already true here</p>
      )}
      {status.kind === 'done' && status.answer.kind === 'odds' && run && (
        <>
          <p className="goal-odds-label muted small">Best line porytools found</p>
          <p className="goal-odds">{wholePercent(status.answer.odds)}</p>
          {'tree' in status.answer && (
            <p className="goal-picked small">
              {`With your choices: ${wholePercent(picksOdds(status.answer.tree.root, lines.picks(goal.id)))}`}
            </p>
          )}
          <ThinningLine thinning={thinningOf(goal)} />
          {status.answer.odds === 0 && <NoWayLine noWay={status.answer.noWay} parts={run.parts} />}
          <SkippedLine count={status.answer.skipped?.length ?? 0} />
          <OutsLine outs={status.answer.outs} cards={run.cards} />
          <NotConsideredLine prints={status.answer.notConsidered} cards={run.cards} />
          <SupportLines cards={run.cards} supportDb={supportDb} />
          {run.unnamedPrizes > 0 && (
            <p className="muted small">
              Includes {run.unnamedPrizes} {plural(run.unnamedPrizes, 'prize', 'prizes')} the log
              doesn&apos;t name: the odds count them as in your deck.
            </p>
          )}
          {/* A run answered with the number alone (a test's stand-in) has no tree. */}
          {'tree' in status.answer && (
            <LineTreeView
              goal={goal.id}
              tree={status.answer.tree}
              solver={lines.solver}
              picks={lines.picks(goal.id)}
              onPick={(key, value) => lines.pick(goal.id, key, value)}
              shownRow={lines.shown?.goal === goal.id ? lines.shown.row : null}
              onShow={lines.onShow}
            />
          )}
        </>
      )}
      {(status.kind === 'tooBig' || (status.kind === 'done' && run)) && (
        <KnowBetterLine
          goal={goal}
          words={`${words}, ${lowerFirst(horizonWords(when))}`}
          run={run}
          feedback={feedback}
          lines={lines}
          supportDb={supportDb}
        />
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

/** Under "Too big for now" (docs/solver.md, "Running it"): the widest draw the line rules
 *  built, and how many draws they worked out. */
function TooBigLine({ report }: { report: TooBigReport | undefined }) {
  if (!report?.widest) return null
  const { card, drawn, groups } = report.widest
  const count = (n: number) => n.toLocaleString('en-US')
  return (
    <p className="muted small">
      Widest draw: {card}, {count(drawn)} {plural(drawn, 'card', 'cards')}, {count(groups)}{' '}
      {plural(groups, 'draw group', 'draw groups')}; {count(report.draws)}{' '}
      {plural(report.draws, 'draw', 'draws')} worked out
    </p>
  )
}

const lowerFirst = (text: string) => text.charAt(0).toLowerCase() + text.slice(1)

/** **Report issue** (docs/solver.md, "Missed lines"): a box for the player's line and a
 *  Copy button for the feedback JSON they send the owner. */
function KnowBetterLine({
  goal,
  words,
  run,
  feedback,
  lines,
  supportDb,
}: {
  goal: StudyGoal
  /** The goal and its horizon in words. */
  words: string
  run: GoalRun | undefined
  feedback: FeedbackContext
  lines: TreeLines
  supportDb: CardDb | null
}) {
  const [open, setOpen] = useState(false)
  const [text, setText] = useState('')
  if (!open)
    return (
      <p className="report-issue">
        <button type="button" className="link" onClick={() => setOpen(true)}>
          Report issue
        </button>
      </p>
    )
  return (
    <div className="report-issue know-better">
      <label>
        <span className="small">
          Please fill in what lines of play are missing, or what looks wrong
        </span>
        <textarea rows={3} value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      <div className="goal-actions">
        <button type="button" onClick={() => setOpen(false)}>
          Close
        </button>
        <CopyButton
          label="Copy"
          className="primary"
          text={() => goalFeedback({ goal, words, run, feedback, lines, supportDb, text })}
        />
      </div>
    </div>
  )
}

/** The feedback JSON for a goal card: Report issue's, and Copy error's (with the error and
 *  no text of the player's). */
function goalFeedback({
  goal,
  words,
  run,
  feedback,
  lines,
  supportDb,
  text,
}: {
  goal: StudyGoal
  words: string
  run: GoalRun | undefined
  feedback: FeedbackContext
  lines: TreeLines
  supportDb: CardDb | null
  text: string
}): string {
  const status = run?.status
  let answer: { odds: number; line: string[] } | null = null
  let outs: string[] = []
  let notConsidered: string[] = []
  let skipped: Skip[] = []
  let solver: SolverReport | undefined
  if (status?.kind === 'failed' || status?.kind === 'tooBig') solver = status.solver
  if (status?.kind === 'done') {
    const a = status.answer
    if (a.kind === 'alreadyTrue') answer = { odds: 1, line: [] }
    else {
      answer = {
        odds: a.odds,
        line: supportDb && 'tree' in a ? lineSentences(supportDb, lines.solver, a.tree) : [],
      }
      const named = (prints: string[]) =>
        prints.flatMap((print) => {
          const card = run?.cards.find((c) => c.prints.includes(print))
          return card ? [card.name] : []
        })
      outs = (a.outs?.outs ?? []).flatMap((out) => {
        const card = run?.cards.find((c) => c.prints.includes(out.print))
        return card ? [outWords(out, card)] : []
      })
      notConsidered = named(a.notConsidered ?? [])
      skipped = a.skipped ?? []
      solver = a.solver
    }
  }
  return feedbackJson({
    node: feedback.node,
    turn: feedback.turn,
    goal,
    goalText: words,
    answer,
    error: status?.kind === 'failed' ? status.message : undefined,
    outs,
    notConsidered,
    skipped,
    solver,
    cardSupport: feedback.cardSupport,
    text,
    study: feedback.study(),
  })
}

/** A button that copies text worked out on click, and says for a moment whether it could. */
function CopyButton({
  label,
  className,
  text,
}: {
  label: string
  className?: string
  text(): string
}) {
  const [copied, setCopied] = useState<'yes' | 'failed' | null>(null)
  useEffect(() => {
    if (!copied) return
    const t = setTimeout(() => setCopied(null), 2000)
    return () => clearTimeout(t)
  }, [copied])
  return (
    <button
      type="button"
      className={className}
      onClick={() =>
        navigator.clipboard.writeText(text()).then(
          () => setCopied('yes'),
          () => setCopied('failed'),
        )
      }
    >
      {copied === 'yes' ? 'Copied' : copied === 'failed' ? "Couldn't copy" : label}
    </button>
  )
}

/**
 * "Outs (4, 1 unsupported)", opened: "Riolu (unsupported), Ultra Ball, Basic Fighting Energy,
 * Lunar Cycle (Lunatone)". The goal's outs, worked out by the solver from the card files
 * (docs/solver.md, "Outs"), in the deck, in the hand and in play, in one list (owner,
 * 2026-12-04), each card named once, so the player can spot a missing or unsupported one. An
 * Ability in play is named with its Pokémon.
 */
function OutsLine({ outs, cards }: { outs: Outs | undefined; cards: Card[] }) {
  // An answer from a test's stand-in may come without outs.
  if (!outs) return null
  const shown: { card: Card; out: Out }[] = []
  for (const out of outs.outs) {
    const card = cards.find((c) => c.prints.includes(out.print))
    const same = (s: { card: Card; out: Out }) =>
      s.card.id === card?.id && (s.out.ability ?? null) === (out.ability ?? null)
    if (card && !shown.some(same)) shown.push({ card, out })
  }
  if (shown.length === 0) return <p className="muted small">Outs: none</p>
  const unsupported = shown.filter((s) => !s.out.supported).length
  return (
    <details className="goal-more small">
      <summary>
        Outs ({shown.length}
        {unsupported > 0 && `, ${unsupported} unsupported`})
      </summary>
      <p>
        {shown.map(({ card, out }, i) => (
          <span key={`${card.id}-${out.ability ?? ''}`}>
            {i > 0 && ', '}
            {out.ability ? (
              <>
                {out.ability} (<CardName card={card} />)
              </>
            ) : (
              <CardName card={card} />
            )}
            {!out.supported && ' (unsupported)'}
          </span>
        ))}
      </p>
    </details>
  )
}

/** An out as the feedback names it: the card's name, an Ability in play with its Pokémon, and
 *  where it is when not in the deck ("Ultra Ball (in your hand)"). */
function outWords(out: Out, card: Card): string {
  if (out.ability) return `${out.ability} (${card.name})`
  return out.place === 'hand' ? `${card.name} (in your hand)` : card.name
}

/** The quiet note under the odds when lines were skipped (ADR 0007): no details on the page,
 *  they go in "Report issue". */
function SkippedLine({ count }: { count: number }) {
  if (count === 0) return null
  return (
    <p className="muted small">
      {count} {plural(count, "line couldn't", "lines couldn't")} be checked: the odds may be low
    </p>
  )
}

/** The quiet note under the odds when thinning wasn't fully checked (docs/solver.md, "The
 *  thinning option"), so a lower number is never silent; none at "All thinning". */
function ThinningLine({ thinning }: { thinning: Thinning }) {
  if (thinning === 'all') return null
  return (
    <p className="muted small thinning-note">
      {thinning === 'noSearches' ? 'No thinning searches' : 'No thinning'}
    </p>
  )
}

/** "Not considered: …": cards with a card file whose effect no line rule classifies, which the
 *  solver never plays (docs/solver.md, "Outs"). */
function NotConsideredLine({ prints, cards }: { prints: string[] | undefined; cards: Card[] }) {
  const shown = (prints ?? []).flatMap((print) => {
    const card = cards.find((c) => c.prints.includes(print))
    return card ? [card] : []
  })
  if (shown.length === 0) return null
  return (
    <details className="goal-more small">
      <summary>Not considered ({shown.length})</summary>
      <p>
        Cards porytools never plays here:{' '}
        {shown.map((card, i) => (
          <span key={card.id}>
            {i > 0 && ', '}
            <CardName card={card} />
          </span>
        ))}
      </p>
    </details>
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
  if (unsupported.length === 0 && drafts === 0) return null
  const summary = [
    unsupported.length > 0 &&
      `${unsupported.length} unsupported ${plural(unsupported.length, 'card', 'cards')}`,
    drafts > 0 && `${drafts} not reviewed yet`,
  ]
    .filter(Boolean)
    .join(' · ')
  return (
    <details className="goal-more small">
      <summary>Card support: {summary}</summary>
      {unsupported.length > 0 && (
        <p>Unsupported cards (treated as blank): {unsupported.map((c) => c.name).join(', ')}</p>
      )}
      {drafts > 0 && (
        <p>
          {drafts} {plural(drafts, "card isn't", "cards aren't")} reviewed yet
        </p>
      )}
    </details>
  )
}
