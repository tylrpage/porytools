// The replay viewer: load a game record and step through it on a picture of the table, with
// the log beside or behind it and a timeline. Design: docs/replay-viewer.md. Loaded lazily
// (App.tsx), so only this page downloads the WASM solver.
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import { useSearchParams } from 'react-router'
import { loadCardDbWithSupport, SUPPORT_DATA_VERSION, type CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import { analysisCards, analysisRunner } from '../game/analysis.ts'
import {
  bothPlayers,
  focusOf,
  isNewGameFromYourDecklist,
  lineThrough,
  passiveOpponent,
  playerName,
  turnPlayer,
  type Focus,
} from '../game/replay.ts'
import { parseDecklist } from '../deck/parse.ts'
import {
  importRunner,
  loadSolver,
  type GameRecord,
  type ImportResult,
  type Knowledge,
  type RecordError,
  type Solver,
  type State,
} from '../game/solver.ts'
import type { Answer } from '../game/types/Answer'
import type { ChoiceKey } from '../game/types/ChoiceKey'
import type { Pick } from '../game/types/Pick'
import type { PlayedPrints } from '../game/types/PlayedPrints'
import type { Viewer as Seen } from '../game/types/Viewer'
import Analysis, {
  type AnalysisPlace,
  type GoalView,
  type GoalWhen,
  type OtherGoal,
  type SetupPlace,
  type TreeLines,
} from '../replay/Analysis.tsx'
import type { LineShown } from '../replay/lineTree.ts'
import type { TreePicks } from '../replay/LineTreeView.tsx'
import { useGoalRuns, type RunSpec } from '../replay/useGoalRuns.ts'
import Board from '../replay/Board.tsx'
import CardFace from '../replay/CardFace.tsx'
import {
  useViewer,
  ViewerContext,
  type BoardPick,
  type Shown,
  type Side,
  type Viewer as ViewerValue,
} from '../replay/context.ts'
import Dialog from '../replay/Dialog.tsx'
import Icon from '../replay/Icons.tsx'
import ImportStart from '../replay/ImportStart.tsx'
import Log from '../replay/Log.tsx'
import PrizePanel from '../replay/PrizePanel.tsx'
import {
  OptionsPanel,
  PrintsPanel,
  QuestionBanner,
  type Asking,
  type BannerStep,
} from '../replay/Question.tsx'
import { sortPrizeOptions } from '../replay/prizeOrder.ts'
import ScrubButton from '../replay/ScrubButton.tsx'
import { anonymizeLog, loadSession, saveSession, type Session } from '../replay/session.ts'
import { anchorItems, moveToRebuilt } from '../replay/reanchor.ts'
import {
  encodeStudy,
  isAvailable,
  studyHasWork,
  type NoteAt,
  type Study,
  type StudyGoal,
  type StudyGroup,
  type StudyNote,
} from '../replay/study.ts'
import ShownDialog from '../replay/ShownDialog.tsx'
import { buildSteps, cardName, turnSpans, type LogStep, type TurnSpan } from '../replay/steps.ts'
import { Player, Text } from '../replay/Text.tsx'
import Timeline from '../replay/Timeline.tsx'
import { useLatest, useWide } from '../replay/hooks.ts'
import { useImport, type Imported } from '../replay/useImport.ts'
import {
  goalOf,
  goalWords,
  playerEntries,
  resolveStored,
  storedRows,
  storedWords,
  type ResolvedPart,
} from '../replay/goals.ts'
import '../replay/replay.css'

type Loaded =
  { status: 'loading' } | { status: 'ready'; solver: Solver } | { status: 'error'; message: string }

function useSolver(): Loaded {
  const [state, setState] = useState<Loaded>({ status: 'loading' })
  useEffect(() => {
    let live = true
    loadSolver().then(
      (solver) => live && setState({ status: 'ready', solver }),
      (e: unknown) => live && setState({ status: 'error', message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [])
  return state
}

export default function Replay() {
  // Support and review matter only with analysis: the Analysis tab loads them the first time
  // it opens.
  const cards = useCardDb()
  const solver = useSolver()
  const failed = cards.status === 'error' ? cards : solver.status === 'error' ? solver : null
  return (
    <div className="replay-page">
      <h1 className="visually-hidden">Replay</h1>
      {failed && <p className="problem error">{failed.message}</p>}
      {!failed && (cards.status === 'loading' || solver.status === 'loading') && (
        <p className="muted">Loading…</p>
      )}
      {cards.status === 'ready' && solver.status === 'ready' && (
        <Loader db={cards.db} solver={solver.solver} />
      )}
    </div>
  )
}

type Parsed = { record: GameRecord; errors: RecordError[] } | { error: string }

function checkRecord(record: GameRecord, solver: Solver): Parsed {
  try {
    return { record, errors: solver.check(record) }
  } catch (e) {
    return { error: (e as Error).message }
  }
}

/** Whether closing the session loses work: goals or notes, or an import still being answered. */
function hasWork(session: Session): boolean {
  if (session.kind === 'study') return studyHasWork(session.study)
  return (
    session.stage !== 'done' || (session.notes ?? []).length > 0 || (session.goals ?? []).length > 0
  )
}

/** The session (docs/live-import.md): nothing open, a Study, or an import. */
function Loader({ db, solver }: { db: CardDb; solver: Solver }) {
  // The odds page's Odds from here (`?new`): New from a decklist, through Start over.
  const [params, setParams] = useSearchParams()
  const [fromOdds, setFromOdds] = useState(() => params.has('new'))
  const [arrival] = useState(() => {
    const saved = loadSession()
    if (!fromOdds || !saved) return { session: saved, confirming: false }
    return hasWork(saved)
      ? { session: saved, confirming: true }
      : { session: null, confirming: false }
  })
  const [session, setSessionState] = useState<Session | null>(arrival.session)
  const [confirming, setConfirming] = useState(arrival.confirming)
  const setSession = useCallback((s: Session | null) => {
    setSessionState(s)
    saveSession(s)
  }, [])
  const startOver = () => (session && hasWork(session) ? setConfirming(true) : setSession(null))
  // Arriving from the odds page: the address loses `?new`, and a Study with nothing to lose
  // is closed for good.
  const arrivedNew = params.has('new')
  useEffect(() => {
    if (!arrivedNew) return
    setParams({}, { replace: true })
    if (!arrival.session) saveSession(null)
  }, [arrivedNew, arrival, setParams])

  const cancel = () => {
    setConfirming(false)
    setFromOdds(false)
  }

  let body: ReactNode
  if (!session)
    body = <ImportStart db={db} solver={solver} onOpen={setSession} fromOdds={fromOdds} />
  else if (session.kind === 'study')
    body = (
      <StudySession
        db={db}
        solver={solver}
        study={session.study}
        onChange={(study) => setSession({ kind: 'study', study })}
        onStartOver={startOver}
      />
    )
  else
    body = (
      <ImportSession
        key={`${session.log}\n${session.deck}`}
        db={db}
        solver={solver}
        session={session}
        onChange={setSession}
        onStartOver={startOver}
      />
    )

  return (
    <>
      {body}
      {confirming && (
        <Dialog label="Start over" className="confirm" onClose={cancel}>
          <h2>Start over?</h2>
          {session?.kind === 'import' && session.stage !== 'done' ? (
            <p>This closes the import. Your answers so far will be lost.</p>
          ) : (
            <p>This closes the Study. Copy it first to keep it.</p>
          )}
          <div className="paste-actions">
            <button type="button" onClick={cancel}>
              Cancel
            </button>
            <button
              type="button"
              className="primary"
              onClick={() => {
                setConfirming(false)
                setSession(null)
              }}
            >
              Start over
            </button>
          </div>
        </Dialog>
      )}
    </>
  )
}

function StudySession({
  db,
  solver,
  study,
  onChange,
  onStartOver,
}: {
  db: CardDb
  solver: Solver
  study: Study
  onChange(study: Study): void
  onStartOver(): void
}) {
  const parsed = useMemo(() => checkRecord(study.record, solver), [study, solver])
  const buttons = (
    <>
      <CopyButton label="Copy Study" text={() => encodeStudy(study)} />
      <button type="button" onClick={onStartOver}>
        Start over
      </button>
    </>
  )
  if ('error' in parsed)
    return (
      <>
        <div className="replay-toolbar">{buttons}</div>
        <p className="problem error">Not a game record: {parsed.error}</p>
      </>
    )
  const tools = (
    <>
      {buttons}
      {parsed.errors.length > 0 && <Problems errors={parsed.errors} />}
    </>
  )
  return (
    <Viewer
      db={db}
      solver={solver}
      record={study.record}
      tools={tools}
      studyNotes={{ notes: study.notes, onChange: (notes) => onChange({ ...study, notes }) }}
      studyGoals={{ goals: study.goals, onChange: (goals) => onChange({ ...study, goals }) }}
    />
  )
}

type ImportState = Extract<Session, { kind: 'import' }>

type Loss = NonNullable<ImportState['held']>

/** The session's notes and goals moved to the same actions of `record` (Change answers). */
function moveStudyItems(session: ImportState, record: GameRecord) {
  const anchors = session.anchors ?? { notes: [], goals: [] }
  return {
    notes: moveToRebuilt(session.notes ?? [], anchors.notes, record),
    goals: moveToRebuilt(session.goals ?? [], anchors.goals, record),
  }
}

/** What finishing would delete, in words (notes quoted, goals as stored), or null. */
function lossSummary(db: CardDb, moved: ReturnType<typeof moveStudyItems>): Loss | null {
  const quote = (text: string) =>
    `\u201c${text.length > 40 ? `${text.slice(0, 40)}\u2026` : text}\u201d`
  const notes = moved.notes.lost.map((n) => quote(n.text))
  const goals = moved.goals.lost.map((g) => storedWords(db, g.rows, g.groups))
  return notes.length === 0 && goals.length === 0 ? null : { notes, goals }
}

/** "Finishing will delete 2 notes: ..." for what couldn't move. */
function LossWarning({ loss }: { loss: Loss }) {
  const count = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`
  const parts = [
    loss.notes.length > 0 && `${count(loss.notes.length, 'note')}: ${loss.notes.join(', ')}`,
    loss.goals.length > 0 && `${count(loss.goals.length, 'goal')}: ${loss.goals.join('; ')}`,
  ].filter(Boolean)
  return (
    <div className="import-note problem warning">
      <p>
        Finishing will delete {parts.join(', and ')}. Their actions aren&apos;t in the game with
        these answers. Go back to change them.
      </p>
    </div>
  )
}

const sameKey = (a: ChoiceKey, b: ChoiceKey) => a.line === b.line && a.slot === b.slot

/** A Live log import (docs/live-import.md, The flow): the opponent's prints questions, the
 *  card questions one at a time, the prize question last, then the finished record. */
function ImportSession({
  db,
  solver,
  session,
  onChange,
  onStartOver,
}: {
  db: CardDb
  solver: Solver
  session: ImportState
  onChange(session: ImportState): void
  onStartOver(): void
}) {
  const { log, deck, prizes, played, answers, stage } = session
  const decklist = useMemo(
    () => parseDecklist(deck, db).lines.map((l) => [l.printId, l.count] as [string, number]),
    [deck, db],
  )
  // Answers before the question shown are fixed; the importer asks the rest.
  const input = useMemo(
    () => ({
      decklist,
      prizes,
      played: stage === 'prints' ? played.slice(0, session.at) : played,
      answers:
        stage === 'prints' ? [] : stage === 'questions' ? answers.slice(0, session.at) : answers,
    }),
    [decklist, prizes, played, answers, stage, session.at],
  )
  const runner = useMemo(() => importRunner(solver), [solver])
  // The prize question is asked last, so every other answer narrows it.
  const job = useImport(runner, log, db, input, stage === 'prizes')
  // While an import runs, the step before it stays on screen (inert), with the session it
  // was for, so a screen always matches its import.
  const fresh = !job.busy && job.done ? { session, done: job.done } : null
  const [last, setLast] = useState(fresh)
  if (fresh && (last?.session !== fresh.session || last.done !== fresh.done)) setLast(fresh)
  const shown = fresh ?? last
  const slow = useDelayed(job.busy, shown ? 300 : 0)
  return (
    <>
      <output className="import-status">{slow ? 'Importing the game…' : ''}</output>
      {job.error && <p className="problem error">The import failed: {job.error}</p>}
      {shown && (
        <div className="import-steps" inert={job.busy}>
          <ImportSteps
            db={db}
            solver={solver}
            session={shown.session}
            imported={shown.done}
            decklist={decklist}
            busy={job.busy}
            onChange={onChange}
            onStartOver={onStartOver}
          />
        </div>
      )}
    </>
  )
}

/** `value`, but turning true only once it has been true for `ms`. */
function useDelayed(value: boolean, ms: number): boolean {
  const [late, setLate] = useState(false)
  useEffect(() => {
    if (!value) return
    const timer = setTimeout(() => setLate(true), ms)
    return () => {
      clearTimeout(timer)
      setLate(false)
    }
  }, [value, ms])
  return value && late
}

/** One step of the import flow, for a finished import of `session`. */
function ImportSteps({
  db,
  solver,
  session,
  imported,
  decklist,
  busy,
  onChange,
  onStartOver,
}: {
  db: CardDb
  solver: Solver
  session: ImportState
  imported: Imported
  decklist: [string, number][]
  /** A newer import is running: this step is on screen only until it's done. */
  busy: boolean
  onChange(session: ImportState): void
  onStartOver(): void
}) {
  const { prizes, played, answers, stage, at } = session
  const { result, prizeQuestion } = imported
  const [reporting, setReporting] = useState(false)
  const prizeOptions = useMemo(() => {
    if (!prizeQuestion) return []
    let end: State | null = null
    try {
      end = solver.fold(result.record)
    } catch {
      // Sorted by the odds order alone.
    }
    return sortPrizeOptions(prizeQuestion.options, decklist, end, db)
  }, [prizeQuestion, solver, result.record, decklist, db])

  const printsQuestion = stage === 'prints' ? result.prints[0] : undefined
  // Your picks are checked as you make them: the import with them (which is the next step's)
  // must still fit the whole game, or Next stays off and the panel says so.
  const current = played[at] as PlayedPrints | undefined
  const checkInput = useMemo(
    () =>
      // Only when the game fits without them, so a stop for any other reason (a line the
      // importer can't read) isn't blamed on the picks.
      !result.stop &&
      printsQuestion &&
      current?.name === printsQuestion.name &&
      current.prints.length > 0
        ? { decklist, prizes, played: [...played.slice(0, at), current], answers: [] }
        : null,
    [result.stop, printsQuestion, current, decklist, prizes, played, at],
  )
  const runner = useMemo(() => importRunner(solver), [solver])
  const check = useImport(runner, session.log, db, checkInput, false)
  const picksFit = !check.busy && !check.error && !check.done?.result.stop
  const question = stage === 'questions' ? result.questions[0] : undefined
  // The prize question is asked unless the log shows you taking all six.
  const taken = result.record.nodes.reduce(
    (n, { action: a }) => (a.type === 'takePrizes' && a.player === 0 ? n + a.count : n),
    0,
  )
  const asksPrizes = taken < 6

  // A stage with nothing (left) to ask moves on; answers past it no longer apply.
  const moveOn: ImportState | null =
    stage === 'prints' && !printsQuestion
      ? { ...session, played: played.slice(0, at), stage: 'questions', at: 0 }
      : stage === 'questions' && !question
        ? { ...session, answers: answers.slice(0, at), stage: asksPrizes ? 'prizes' : 'done' }
        : stage === 'prizes' && !asksPrizes
          ? { ...session, stage: 'done' }
          : null
  useEffect(() => {
    if (moveOn && !busy) onChange(moveOn)
  })

  // The steps, as the banner counts them. Card questions a pending prints question covers
  // aren't counted: one print settles them.
  const covered = (key: ChoiceKey) =>
    result.prints.some((p) => p.covers.some((k) => sameKey(k, key)))
  const printSteps = stage === 'prints' ? at + result.prints.length : played.length
  const cardSteps =
    stage === 'prints'
      ? result.questions.filter((q) => !covered(q.key)).length
      : stage === 'questions'
        ? at + result.questions.length
        : answers.length
  const count = printSteps + cardSteps + (asksPrizes ? 1 : 0)
  // Back from the first card question, or from the prize question.
  const lastBefore = (from: 'questions' | 'prizes'): ImportState | null =>
    from === 'prizes' && answers.length > 0
      ? { ...session, stage: 'questions', at: answers.length - 1 }
      : played.length > 0
        ? { ...session, stage: 'prints', at: played.length - 1 }
        : null
  const go = (next: ImportState | null) => {
    setSkipping(null)
    if (next) onChange(next)
  }

  const where =
    stage === 'prizes'
      ? 'At the prize question'
      : printsQuestion
        ? `At question ${at + 1}: ${printsQuestion.prompt}`
        : question
          ? `At question ${printSteps + at + 1}: ${question.prompt} (line ${question.key.line}: "${question.text}")`
          : 'After the import finished'
  const report = reporting && (
    <ReportDialog
      text={(note) => bugReportText(session, result, where, note)}
      onClose={() => setReporting(false)}
    />
  )
  const importStop = result.stop && (
    <div className="import-note problem error">
      <p>
        The import stopped at line {result.stop.line} (&ldquo;{result.stop.text}&rdquo;):{' '}
        {result.stop.message} The replay shows the game up to there.
      </p>
      <button type="button" onClick={() => setReporting(true)}>
        Report a problem
      </button>
    </div>
  )
  // Change answers: the notes and goals follow their actions into the rebuilt record. On the
  // last step, say which ones can't and will be deleted by finishing.
  const lastStep =
    stage === 'prizes' || (stage === 'questions' && !asksPrizes && result.questions.length === 1)
  const rebuilt =
    session.anchors && (stage === 'done' || lastStep)
      ? moveStudyItems(session, result.record)
      : null
  const loss = rebuilt && lossSummary(db, rebuilt)
  // What the user was last warned about (set when finishing sent them back) is what shows.
  const warned = lastStep && session.held ? session.held : loss
  const finishWarning = stage !== 'done' && warned && <LossWarning loss={warned} />
  const stopNote = (
    <>
      {importStop}
      {finishWarning}
    </>
  )
  // Done after Change answers: the notes and goals settle on the rebuilt record's nodes.
  useEffect(() => {
    if (!rebuilt || stage !== 'done' || busy) return
    // The last pick changed the record: if that loses something the user wasn't warned
    // about, back to the last step with the warning instead of finishing.
    if (loss && JSON.stringify(loss) !== JSON.stringify(session.held))
      return onChange({
        ...session,
        ...(asksPrizes
          ? { stage: 'prizes' as const }
          : { stage: 'questions' as const, at: answers.length - 1 }),
        held: loss,
      })
    onChange({
      ...session,
      notes: rebuilt.notes.moved,
      goals: rebuilt.goals.moved,
      anchors: undefined,
      held: undefined,
    })
  })
  const banner = {
    startOver: () => {
      setSkipping(null)
      onStartOver()
    },
    report: () => setReporting(true),
  }

  // Skip on a prints question: the first print shown, then the next ones until the game fits.
  // `skipping` is the step it was pressed on; any other change of step or picks clears it.
  const [skipping, setSkipping] = useState<number | null>(null)
  const savedPrints = played[at] as PlayedPrints | undefined
  const skipPicks =
    printsQuestion && savedPrints?.name === printsQuestion.name ? savedPrints.prints : []
  const skipActive =
    skipping === at &&
    !!printsQuestion &&
    !(skipPicks.length === printsQuestion.options.length && !check.busy && !picksFit)
  const setPrints = (name: string, prints: string[]) =>
    onChange({
      ...session,
      played: [...played.slice(0, at), { name, prints }, ...played.slice(at + 1)],
    })
  useEffect(() => {
    if (!skipActive || busy || !printsQuestion || skipPicks.length === 0 || check.busy) return
    if (picksFit) return onChange({ ...session, at: at + 1 })
    const more = db.newestFirst(printsQuestion.options).find((p) => !skipPicks.includes(p))
    if (more)
      setPrints(
        printsQuestion.name,
        printsQuestion.options.filter((o) => o === more || skipPicks.includes(o)),
      )
  })

  if (moveOn) return null

  if (printsQuestion) {
    const saved = played[at] as PlayedPrints | undefined
    const picked =
      saved?.name === printsQuestion.name
        ? saved.prints.filter((p) => printsQuestion.options.includes(p))
        : []
    const step: BannerStep = {
      ...banner,
      prompt: printsQuestion.prompt,
      index: at,
      count,
      ready: picked.length > 0 && picksFit,
      back: () => go({ ...session, at: at - 1 }),
      next: () => go({ ...session, at: at + 1 }),
      skip: () => {
        setSkipping(at)
        setPrints(printsQuestion.name, [db.newestFirst(printsQuestion.options)[0]])
      },
      skipping: skipActive,
    }
    // The board stops just before the first copy in question.
    const nodes = result.questions.filter((q) => covered(q.key)).map((q) => q.node)
    return (
      <>
        <Viewer
          key={`p${at}`}
          db={db}
          solver={solver}
          record={result.record}
          tools={null}
          step={step}
          stopAt={nodes.length > 0 ? Math.min(...nodes) : undefined}
          notes={stopNote}
          panel={{
            highlight: { prints: printsQuestion.options },
            content: (
              <PrintsPanel
                question={printsQuestion}
                picked={picked}
                problem={
                  picked.length > 0 && !check.busy && !picksFit
                    ? `The game doesn't fit with only these: pick more of the ${printsQuestion.name} prints you saw.`
                    : null
                }
                onChange={(prints) => {
                  setSkipping(null)
                  setPrints(printsQuestion.name, prints)
                }}
                onReport={() => setReporting(true)}
              />
            ),
          }}
        />
        {report}
      </>
    )
  }

  if (question) {
    const saved = answers[at] as Answer | undefined
    const picked =
      saved && sameKey(saved.key, question.key) && question.options.includes(saved.pick)
        ? saved.pick
        : null
    const asking: Asking = {
      question,
      picked,
      confirm: (pick) =>
        onChange({
          ...session,
          answers: [...answers.slice(0, at), { key: question.key, pick }, ...answers.slice(at + 1)],
        }),
    }
    const step: BannerStep = {
      ...banner,
      prompt: question.prompt,
      line: question.text,
      index: printSteps + at,
      count,
      ready: picked !== null,
      back: () => go(at === 0 ? lastBefore('questions') : { ...session, at: at - 1 }),
      // After the last one, the prize question (moveOn).
      next: () => go({ ...session, at: at + 1 }),
      // The first option as the panel shows it: every option fits the game.
      skip: () => {
        const [first] = question.options.every((o) => typeof o === 'string')
          ? db.newestFirst(question.options)
          : question.options
        onChange({
          ...session,
          answers: [
            ...answers.slice(0, at),
            { key: question.key, pick: first },
            ...answers.slice(at + 1),
          ],
          at: at + 1,
        })
      },
    }
    return (
      <>
        <Viewer
          key={`q${at}`}
          db={db}
          solver={solver}
          record={result.record}
          tools={null}
          step={step}
          asking={asking}
          stopAt={question.node}
          notes={stopNote}
        />
        {report}
      </>
    )
  }

  if (stage === 'prizes' && prizeQuestion) {
    const step: BannerStep = {
      ...banner,
      prompt: 'What were your prize cards?',
      index: count - 1,
      count,
      ready: true,
      back: () => go(lastBefore('prizes')),
      // Finishing from here was warned about (the whole game is shown).
      next: () => go({ ...session, stage: 'done', held: loss ?? undefined }),
    }
    // The whole game: you fill in prizes knowing what happened.
    return (
      <>
        <Viewer
          key="prizes"
          db={db}
          solver={solver}
          record={result.record}
          tools={null}
          step={step}
          openAtEnd
          notes={stopNote}
          panel={{
            highlight: 'prizes',
            content: (
              <PrizePanel
                question={{ ...prizeQuestion, options: prizeOptions }}
                filled={prizes}
                onChange={(p) => onChange({ ...session, prizes: p })}
                onReport={() => setReporting(true)}
              />
            ),
          }}
        />
        {report}
      </>
    )
  }

  // Change answers starts from the last step: the prize question, or the last question.
  const change: ImportState | null = asksPrizes
    ? { ...session, stage: 'prizes' }
    : answers.length > 0
      ? { ...session, stage: 'questions', at: answers.length - 1 }
      : lastBefore('questions')
  const tools = (
    <>
      <CopyButton
        label="Copy Study"
        text={() =>
          encodeStudy({
            record: result.record,
            notes: session.notes ?? [],
            goals: session.goals ?? [],
          })
        }
      />
      {change && (
        <button
          type="button"
          onClick={() =>
            go({
              ...change,
              anchors: {
                notes: anchorItems(session.notes ?? [], result.record),
                goals: anchorItems(session.goals ?? [], result.record),
              },
            })
          }
        >
          Change answers
        </button>
      )}
      <button type="button" onClick={() => setReporting(true)}>
        Report a problem
      </button>
      <button type="button" onClick={onStartOver}>
        Start over
      </button>
    </>
  )
  const notes = (
    <>
      {stopNote}
      {result.unknownCards.length > 0 && (
        <p className="import-note muted small">
          The import doesn&apos;t know these cards yet: {result.unknownCards.join(', ')}.
        </p>
      )}
    </>
  )
  return (
    <>
      <Viewer
        key="done"
        db={db}
        solver={solver}
        record={result.record}
        tools={tools}
        notes={notes}
        studyNotes={{
          notes: rebuilt ? rebuilt.notes.moved : (session.notes ?? []),
          onChange: (n) => onChange({ ...session, notes: n }),
        }}
        studyGoals={{
          goals: rebuilt ? rebuilt.goals.moved : (session.goals ?? []),
          onChange: (g) => onChange({ ...session, goals: g }),
        }}
      />
      {report}
    </>
  )
}

/** Report a problem: what went wrong in your words, then a bug report to copy and send to
 *  the site owner. Reachable from every import step (docs/live-import.md). */
function ReportDialog({ text, onClose }: { text(note: string): string; onClose(): void }) {
  const [note, setNote] = useState('')
  return (
    <Dialog label="Report a problem" className="paste" onClose={onClose}>
      <h2>Report a problem</h2>
      <p className="muted small">
        Say what went wrong (e.g. &ldquo;my prize was Switch, but it isn&apos;t offered&rdquo;). The
        report adds your log with both usernames replaced, your decklist, your answers so far and
        the site version. Copy it and send it to the site owner.
      </p>
      <textarea
        className="decklist-input"
        aria-label="What went wrong?"
        placeholder="What went wrong?"
        value={note}
        onChange={(e) => setNote(e.target.value)}
        rows={5}
      />
      <div className="paste-actions">
        <CopyButton label="Copy bug report" text={() => text(note)} />
      </div>
    </Dialog>
  )
}

/** The bug report, as Markdown. */
function bugReportText(
  session: ImportState,
  result: ImportResult,
  where: string,
  note: string,
): string {
  const fence = (lang: string, text: string) => `\`\`\`${lang}\n${text.trim()}\n\`\`\``
  const stop = result.stop
  return [
    '## Live log import problem',
    note.trim() || '(no description)',
    `${where}. Site version: ${__COMMIT__}.`,
    stop
      ? `The import stopped at line ${stop.line}: \`${stop.text}\`\n\n${stop.message}`
      : 'The import did not stop.',
    '### Decklist',
    fence('', session.deck),
    "### The opponent's prints",
    fence('json', JSON.stringify(session.played)),
    '### Prizes filled in',
    fence('json', JSON.stringify(session.prizes)),
    '### Answers so far',
    fence('json', JSON.stringify(session.answers)),
    '### Live log (usernames replaced)',
    fence('', anonymizeLog(session.log)),
  ].join('\n\n')
}

/** Copies text to the clipboard and says so for a moment. */
function CopyButton({ label, text }: { label: string; text: () => string }) {
  const [copied, setCopied] = useState<'yes' | 'failed' | null>(null)
  useEffect(() => {
    if (!copied) return
    const t = setTimeout(() => setCopied(null), 2000)
    return () => clearTimeout(t)
  }, [copied])
  return (
    <button
      type="button"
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

/** `check` problems as a warning count that opens into the list. */
function Problems({ errors }: { errors: RecordError[] }) {
  return (
    <details className="replay-problems">
      <summary className="problem warning">
        ⚠ {errors.length} problem{errors.length === 1 ? '' : 's'}
      </summary>
      <ul className="problems">
        {errors.map((e, i) => (
          <li key={i} className="problem warning">
            {e.node !== null && `Action ${e.node + 1}: `}
            {e.message}
          </li>
        ))}
      </ul>
    </details>
  )
}

function Viewer({
  db,
  solver,
  record,
  tools,
  step,
  asking,
  stopAt,
  openAtEnd,
  notes,
  studyNotes,
  studyGoals,
  panel,
}: {
  db: CardDb
  solver: Solver
  record: GameRecord
  tools: ReactNode
  /** An import step: its banner replaces the toolbar. */
  step?: BannerStep
  /** A card question, answered on the board or in the options panel. */
  asking?: Asking
  /** The game stops just before this node (later picks may still change) and opens there. */
  stopAt?: number
  /** Opens at the end of the main line (the prize question shows the whole game). */
  openAtEnd?: boolean
  /** Shown above the board. */
  notes?: ReactNode
  /** The Study's notes (Study.notes), written in the log; none without this. */
  studyNotes?: { notes: StudyNote[]; onChange(notes: StudyNote[]): void }
  /** The Study's goals (Study.goals); without this they last only while the page is open. */
  studyGoals?: { goals: StudyGoal[]; onChange(goals: StudyGoal[]): void }
  /** A question answered off the board (the prints and prize questions): it takes the
   *  board's place, and the banner switches between the two. `highlight` is what the board
   *  outlines at the question: the copies of these prints the action in question moves, or
   *  your prizes. */
  panel?: QuestionPanelSpec
}) {
  const wide = useWide()
  // All-seeing records can be shown as either player saw them.
  const [view, setView] = useState<Seen>(record.viewpoint)
  // The line shown runs through `tip` (undefined: the main line); `pos` is how many of its
  // actions have happened.
  const [tip, setTip] = useState<number | undefined>(undefined)
  // A question opens on the board just before its action (`at` is clamped to that).
  const [pos, setPos] = useState(stopAt === undefined && !openAtEnd ? 0 : Number.MAX_SAFE_INTEGER)
  const [shownStack, setShownStack] = useState<Shown[]>([])
  const [logOpen, setLogOpen] = useState(false)
  // Analysis: a tab beside the log in the wide view, a sheet like the log's on a phone.
  // The goals: the Study's, or (an import still going) kept while the page is open.
  const [localGoals, setLocalGoals] = useState<StudyGoal[]>([])
  const goalBook = studyGoals ?? { goals: localGoals, onChange: setLocalGoals }
  // Which tab first: Analysis for a new game or a Study with goals at its first node, else
  // Log; after that the user's pick.
  const [tab, setTabState] = useState<Tab>(
    () =>
      savedTab() ??
      (isNewGameFromYourDecklist(record) || goalBook.goals.some((g) => g.node === null)
        ? 'analysis'
        : 'log'),
  )
  const setTab = (t: Tab) => {
    setTabState(t)
    saveTab(t)
  }
  const [analysisSheet, setAnalysisSheet] = useState(false)
  const analysisOpen = wide ? tab === 'analysis' : analysisSheet
  const supportDb = useSupportDb(analysisOpen)
  const [runner] = useState(analysisRunner)
  useEffect(() => () => runner.dispose(), [runner])
  const goals = useGoalRuns(runner)
  const runCards = useMemo(() => analysisCards(db, record), [db, record])
  // A question answered off the board shows its panel first; the banner switches.
  const [boardShown, setBoardShown] = useState(false)

  const shown = useMemo(
    () => (view === record.viewpoint || view === 'all' ? record : solver.project(record, view)),
    [record, view, solver],
  )
  // Both players (view 'all'): each player's projection, to show each side as its owner
  // knew it. The record's full truth never shows here.
  const owners = useMemo(
    () =>
      view === 'all' ? ([solver.project(record, 0), solver.project(record, 1)] as const) : null,
    [record, view, solver],
  )
  const mLine = useMemo(() => {
    const full = lineThrough(shown, tip)
    const end = stopAt === undefined ? -1 : full.indexOf(stopAt)
    return end < 0 ? full : full.slice(0, end)
  }, [shown, tip, stopAt])
  // A line of a goal's tree on the board (docs/replay-viewer.md, "The line tree"): its own
  // record, never the Study's. `linePos` is how many of its actions have happened.
  const [lineShown, setLineShown] = useState<LineShown | null>(null)
  const [linePos, setLinePos] = useState(0)
  // The trees' folding, by goal, and where the Analysis tab was scrolled to: kept here so a
  // phone's sheet reopens where it was.
  const [treePicks, setTreePicks] = useState<ReadonlyMap<number, TreePicks>>(new Map())
  const analysisScroll = useRef(0)
  const lineView = useMemo(() => {
    if (!lineShown) return null
    const { record: r, count } = lineShown
    const path = lineThrough(r, r.nodes.length - 1)
    return { record: r, path, from: path.length - count }
  }, [lineShown])
  const line = lineView ? lineView.path : mLine

  // The state before any action, then after each one; stops at the first action that fails.
  const mainFolds = useMemo(
    () => foldLine(solver, shown, mLine, owners),
    [shown, owners, mLine, solver],
  )
  const lineFolds = useMemo(
    () => lineView && foldLine(solver, lineView.record, lineView.path, null),
    [lineView, solver],
  )
  const { states, foldError } = lineFolds ?? mainFolds
  const mStates = mainFolds.states

  // Notes sit on the start and the record's main line only.
  const mainLine = useMemo(() => new Set(lineThrough(record)), [record])
  const noteMarks = useMemo(
    () =>
      new Map<NoteAt, string>(
        (studyNotes?.notes ?? [])
          .filter((n) => n.node === null || mainLine.has(n.node))
          .map((n) => [n.node, n.text]),
      ),
    [studyNotes?.notes, mainLine],
  )
  // Node 0 of a new game from your decklist (docs/replay-viewer.md, The node 0 board).
  const newGame = isNewGameFromYourDecklist(record)
  const start = newGame ? 'New game from your decklist' : 'Start of the game'
  // What the board, log and timeline show: the line's record while a line is open.
  const dShown = lineView?.record ?? shown
  const steps = useMemo(() => buildSteps(db, dShown, line, states), [db, dShown, line, states])
  const spans = useMemo(() => turnSpans(steps), [steps])
  // The Study's own line, for the analysis at the goal's node.
  const mSteps = useMemo(
    () => (lineView ? buildSteps(db, shown, mLine, mStates) : steps),
    [lineView, db, shown, mLine, mStates, steps],
  )
  const mSpans = useMemo(() => (lineView ? turnSpans(mSteps) : spans), [lineView, mSteps, spans])

  const last = states.length - 1
  const mAt = Math.max(0, Math.min(pos, mStates.length - 1))
  const at = lineView ? Math.max(0, Math.min(linePos, last)) : mAt
  const seek = (p: number) => (lineView ? setLinePos(p) : setPos(p))
  const showLine = (l: LineShown) => {
    setLineShown(l)
    const path = lineThrough(l.record, l.record.nodes.length - 1)
    setLinePos(path.length - l.count + l.at)
    // On a phone the sheet closes to show the board.
    setAnalysisSheet(false)
  }
  const state = states[at] as State | undefined
  const abilityUsed = useMemo(
    () => new Set(state ? solver.abilitiesUsed(state) : []),
    [state, solver],
  )
  const current = at > 0 ? steps[at - 1] : null
  // What the viewpoint's player knew here, from the record as recorded (an all-seeing one
  // knows the prizes a player saw at their first deck search). Both players: each side as
  // its owner knew it.
  const knowledge = useMemo(() => {
    if (!state) return null
    try {
      if (lineView)
        return solver.knowledge(
          lineView.record,
          at > 0 ? line[at - 1] : undefined,
          lineView.record.viewpoint === 'all' ? 'both' : lineView.record.viewpoint,
        )
      return solver.knowledge(
        record,
        at > 0 ? line[at - 1] : undefined,
        view === 'all' ? 'both' : view,
      )
    } catch (e) {
      console.error('Replay knowledge failed; showing every prize face down', e)
      // Never more than they knew: every prize face down, no opponent's deck list.
      const side = (p: number) => ({ prizes: state.players[p].prizes.map((id) => ({ id })) })
      return { players: [side(0), side(1)] } satisfies Knowledge
    }
  }, [record, lineView, line, at, view, state, solver])
  // The bottom player: the record's viewpoint, or Player 1 for an all-seeing one.
  const bottom = dShown.viewpoint === 'all' ? 0 : dShown.viewpoint
  // In a new game from your decklist the passive opponent's cards are unknown: before any
  // are dealt, their area is only their name.
  const passive = newGame ? passiveOpponent(record) : null
  const onlyNamed = passive !== null && state && nothingDealt(state, passive) ? passive : null

  const goToNode = (node: number) => {
    setLineShown(null)
    setTip(node)
    setPos(lineThrough(shown, node).indexOf(node) + 1)
  }

  const spanIndex = spans.findIndex((s) => at >= s.from && at <= s.to)
  const prevTurn = () => {
    const s = spans[spanIndex]
    seek(at > s.from || spanIndex === 0 ? s.from : spans[spanIndex - 1].from)
  }
  const nextTurn = () => seek(spans[spanIndex + 1]?.from ?? last)

  // Analysis at the node shown (docs/replay-viewer.md, The Analysis tab): always the turn
  // player's knowledge; at "Ended your turn", from just before the turn ended.
  const nodeShown: NoteAt = mAt > 0 ? mLine[mAt - 1] : null
  const endedTurn = nodeShown !== null && shown.nodes[nodeShown].action.type === 'endTurn'
  const from = endedTurn ? mAt - 1 : mAt
  const fromState = mStates[from] as State | undefined
  const mover =
    fromState?.phase === 'play' && fromState.firstPlayer !== null
      ? turnPlayer(fromState.turn, fromState.firstPlayer)
      : null
  const yourTurn = mover !== null && (record.viewpoint === 'all' || record.viewpoint === mover)
  // At node 0 of a new game or an import's setup nodes: setup goals, for the record's player
  // (Player 1 on an all-seeing record), going first or second as the record says, if it does.
  const inSetup = fromState?.phase === 'setup'
  const you = record.viewpoint === 'all' ? 0 : record.viewpoint
  const analyst = yourTurn ? mover : inSetup ? you : null
  const firstPlayer = states.at(-1)?.firstPlayer ?? null
  const setup: SetupPlace | null = inSetup
    ? { going: firstPlayer === null ? null : firstPlayer === you ? 'first' : 'second' }
    : null
  const entries = useMemo(
    () => (fromState && analyst !== null ? playerEntries(db, record, fromState, analyst) : []),
    [db, record, fromState, analyst],
  )
  // Goals live in the Study on the main line (the start and the record's own nodes).
  const onMainLine = nodeShown === null || mainLine.has(nodeShown)
  /** What a run of these rows needs, at the node shown. */
  const specOf = (goal: StudyGoal): RunSpec | null => {
    if (analyst === null || !isAvailable(goal)) return null
    const node = from > 0 ? mLine[from - 1] : undefined
    let unnamedPrizes = 0
    try {
      const known = solver.knowledge(record, node, analyst as 0 | 1)
      unnamedPrizes = known.players[analyst].ownDeck?.unnamedPrizes ?? 0
    } catch {
      // No line about unnamed prizes.
    }
    const parts = resolveStored(entries, goal.rows, goal.groups)
    return {
      job: {
        record: JSON.stringify(record),
        node,
        goal: JSON.stringify(goalOf(db, parts)),
        horizon: goal.horizon,
        cards: runCards,
        ...(goal.going ? { going: goal.going } : {}),
      },
      cards: entries.map((e) => e.card),
      unnamedPrizes,
    }
  }
  const allGoals = goalBook.goals
  const goalsHere = onMainLine ? allGoals.filter((g) => g.node === nodeShown) : []
  const canRun = analyst !== null && entries.length > 0
  // A goal runs when its node is reached, once: moving away and back keeps its result.
  useEffect(() => {
    if (!canRun) return
    for (const g of goalsHere) {
      if (goals.has(g.id)) continue
      const spec = specOf(g)
      if (spec) goals.start(g.id, spec)
    }
  })
  /** A goal's rows and its custom groups (none kept when it has none). */
  const goalBody = (parts: ResolvedPart[][], groups: StudyGroup[]) => ({
    rows: storedRows(parts),
    ...(groups.length > 0 ? { groups } : {}),
  })
  const addGoal = (parts: ResolvedPart[][], groups: StudyGroup[], when: GoalWhen) => {
    const id = allGoals.reduce((m, g) => Math.max(m, g.id + 1), 0)
    goalBook.onChange([...allGoals, { id, node: nodeShown, ...goalBody(parts, groups), ...when }])
  }
  const editGoal = (id: number, parts: ResolvedPart[][], groups: StudyGroup[], when: GoalWhen) => {
    goalBook.onChange(
      allGoals.map((g) => {
        if (g.id !== id) return g
        const { groups: _, going: _going, ...rest } = g
        return { ...rest, ...goalBody(parts, groups), ...when }
      }),
    )
    goals.forget(id)
  }
  const deleteGoal = (id: number) => {
    goals.forget(id)
    goalBook.onChange(allGoals.filter((g) => g.id !== id))
  }
  const noteGoal = (id: number, text: string | null) =>
    goalBook.onChange(
      allGoals.map((g) => {
        if (g.id !== id) return g
        const { note: _, ...rest } = g
        return text === null ? rest : { ...rest, note: text }
      }),
    )
  const goalViews: GoalView[] = goalsHere.map((goal) => ({
    goal,
    words: canRun
      ? goalWords(resolveStored(entries, goal.rows, goal.groups))
      : storedWords(db, goal.rows, goal.groups),
    available: isAvailable(goal),
    run: goals.runs.get(goal.id),
  }))
  const otherGoals: OtherGoal[] = allGoals
    .filter((g) => g.node !== nodeShown && (g.node === null || mainLine.has(g.node)))
    .map((goal) => ({
      goal,
      label: `${mSteps.find((s) => s.node === goal.node)?.turnText ?? 'Start'}: ${storedWords(db, goal.rows, goal.groups)}`,
    }))
  // Goal markers and log icons: the nodes with goals.
  const goalNodes = useMemo(
    () => new Map<NoteAt, string>(allGoals.map((g) => [g.node, storedWords(db, g.rows, g.groups)])),
    [allGoals, db],
  )
  const jumpToGoal = (node: NoteAt) => {
    setLineShown(null)
    if (node === null) setPos(0)
    else goToNode(node)
  }
  /** The log's goal icon: there, with Analysis open. */
  const openGoals = (node: NoteAt) => {
    jumpToGoal(node)
    if (wide) setTabState('analysis')
    else {
      setLogOpen(false)
      setAnalysisSheet(true)
    }
  }
  // On a player's record, the other player's turns: a jump to your nearest turn.
  const ownTurns =
    record.viewpoint === 'all' ? [] : mSpans.filter((s) => s.owner === record.viewpoint)
  const distance = (s: TurnSpan) => (mAt < s.from ? s.from - mAt : mAt > s.to ? mAt - s.to : 0)
  const nearest = ownTurns.reduce<TurnSpan | null>(
    (best, s) => (best === null || distance(s) < distance(best) ? s : best),
    null,
  )
  const place: AnalysisPlace = !onMainLine
    ? { kind: 'notMainLine' }
    : canRun
      ? { kind: 'turn', entries, setup, onFind: addGoal }
      : {
          kind: 'notYourTurn',
          jump: nearest && {
            label: `Go to ${nearest.text.replace(/^Your/, 'your')}`,
            go: () => setPos(nearest.from),
          },
        }

  const onKey = (e: KeyboardEvent | globalThis.KeyboardEvent) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return
    const key = e.key
    if (key === 'ArrowLeft') (e.shiftKey ? prevTurn : () => seek(at - 1))()
    else if (key === 'ArrowRight') (e.shiftKey ? nextTurn : () => seek(at + 1))()
    else if (key === 'Home') seek(0)
    else if (key === 'End') seek(last)
    else if (key === 'Escape' && lineView) setLineShown(null)
    else return
    e.preventDefault()
  }
  const onKeyRef = useLatest(onKey)
  // The same keys anywhere on the page, except while typing or in a dialog.
  useEffect(() => {
    const listener = (e: globalThis.KeyboardEvent) => {
      const t = e.target
      if (t instanceof Element && t.closest('input, textarea, select, dialog')) return
      onKeyRef.current(e)
    }
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [onKeyRef])

  const side = useCallback((p: number): Side => (p === bottom ? 'a' : 'b'), [bottom])
  const name = useCallback((p: number) => playerName(dShown.viewpoint, p), [dShown.viewpoint])
  const show = useCallback((s: Shown) => setShownStack((st) => [...st, s]), [])
  const closeShown = useCallback(() => setShownStack([]), [])

  const confirm = (pick: Pick) => {
    asking?.confirm(pick)
    setShownStack([])
  }
  // Card instances that are all on the board at the question are picked there; anything
  // else in the options panel. Decided at the question, not where you've scrubbed to.
  const atQuestion = states[last] as State | undefined
  const onBoard =
    asking !== undefined &&
    atQuestion !== undefined &&
    asking.question.options.every((o) => typeof o === 'number' && isOnBoard(atQuestion, bottom, o))
  const questionPanel: QuestionPanelSpec | undefined =
    panel ??
    (asking && !onBoard && state
      ? {
          highlight: {
            prints: asking.question.options.filter((o) => typeof o === 'string'),
          },
          content: (
            <OptionsPanel
              asking={{ ...asking, confirm }}
              onReport={step?.report ?? (() => {})}
              printOf={(pick) =>
                typeof pick === 'string' ? pick : (state.cards[pick]?.card ?? null)
              }
            />
          ),
        }
      : undefined)
  const highlight = questionPanel?.highlight
  // As a string, so a new panel each render doesn't redo the fold.
  const highlightKey =
    highlight === undefined ? null : highlight === 'prizes' ? 'prizes' : highlight.prints.join('\n')
  // What the board outlines at the question, when it can: the cards in question.
  const questionFocus = useMemo((): Focus | null => {
    if (highlightKey === null || !atQuestion) return null
    if (highlightKey === 'prizes')
      return { touched: new Set(atQuestion.players[bottom].prizes), decks: new Set(), seen: [] }
    if (stopAt === undefined || !shown.nodes[stopAt]) return null
    try {
      const prints = highlightKey.split('\n')
      const after = solver.fold(shown, stopAt)
      const focus = focusOf(shown.nodes[stopAt].action, atQuestion, after)
      // Only the copies whose print is asked about, unless the record can't tell them apart.
      const ids = [...focus.touched].filter((id) => {
        const print = after.cards[id]?.card
        return print != null && prints.includes(print)
      })
      if (ids.length === 0) return { ...focus, seen: [] }
      // A card still in the deck (drawn or searched by this action): its deck.
      const decks = new Set(
        ids.filter((id) => !atQuestion.cards[id]).map((id) => after.cards[id].owner),
      )
      return { touched: new Set(ids), decks, seen: [] }
    } catch {
      return null
    }
  }, [highlightKey, atQuestion, bottom, stopAt, shown, solver])
  const boardPick: BoardPick | null =
    onBoard && at === last
      ? {
          options: new Set(asking.question.options as number[]),
          picked: typeof asking.picked === 'number' ? asking.picked : null,
          confirm,
        }
      : null
  const ctx: ViewerValue | null = state
    ? {
        // Support marks show while Analysis is open, and only then.
        db: analysisOpen && supportDb ? supportDb : db,
        state,
        knowledge,
        abilityUsed,
        // The options' outlines are the only highlight while picking; at a question answered
        // off the board, the cards in question.
        focus: boardPick
          ? null
          : at === last && questionFocus
            ? questionFocus
            : (current?.focus ?? null),
        hitText: at === last && questionFocus ? 'in question' : 'changed by this action',
        pick: boardPick,
        side,
        name,
        show,
        closeShown,
      }
    : null

  const viewMenu = record.viewpoint === 'all' && (
    <label className="replay-view">
      Viewpoint{' '}
      <select
        value={String(view)}
        onChange={(e) =>
          setView(e.target.value === 'all' ? 'all' : (Number(e.target.value) as 0 | 1))
        }
      >
        <option value="all">Both players</option>
        <option value="0">Player 1</option>
        <option value="1">Player 2</option>
      </select>
    </label>
  )

  const topBar = step ? (
    <QuestionBanner
      step={step}
      view={
        questionPanel && {
          board: boardShown,
          toggle: () => {
            setShownStack([])
            setBoardShown((b) => !b)
          },
        }
      }
    />
  ) : (
    <div className="replay-toolbar">
      {tools}
      {viewMenu}
    </div>
  )

  if (!state || !ctx)
    return (
      <>
        {topBar}
        {notes}
        <p className="problem error">{foldError}</p>
      </>
    )

  const turnText = current?.turnText ?? 'Setup'
  const positionText =
    at === 0 ? `Start, of ${last} actions` : `Action ${at} of ${last}, ${turnText}`
  const result =
    state.result && (state.result.winner === null ? 'Tie' : `${name(state.result.winner)} won`)

  // Lines take no notes.
  const noteBook = !lineView &&
    studyNotes && {
      notes: studyNotes.notes,
      mainLine,
      onChange: studyNotes.onChange,
    }
  const lineStart =
    lineView && lineShown ? { pos: lineView.from + 1, label: lineShown.label } : undefined
  const log = (
    <Log
      steps={steps}
      at={at}
      start={start}
      onJump={seek}
      onBranch={goToNode}
      noteBook={noteBook || undefined}
      goalNodes={lineView ? undefined : goalNodes}
      onGoals={openGoals}
      lineStart={lineStart}
    />
  )
  const treeLines: TreeLines = {
    solver,
    picks: (goal) => treePicks.get(goal) ?? new Map(),
    pick: (goal, key, value) =>
      setTreePicks((m) => new Map(m).set(goal, new Map(m.get(goal)).set(key, value))),
    shown: lineShown,
    onShow: showLine,
  }
  const analysis = (
    <Analysis
      key={String(nodeShown)}
      place={place}
      goals={goalViews}
      others={otherGoals}
      supportDb={supportDb}
      onCancel={goals.cancel}
      onRerun={goals.rerun}
      onEdit={editGoal}
      onDelete={deleteGoal}
      onNote={noteGoal}
      onJump={jumpToGoal}
      lines={treeLines}
      feedback={{
        node: nodeShown,
        turn: mSteps.find((s) => s.node === nodeShown)?.turnText ?? 'Setup',
        cardSupport: String(SUPPORT_DATA_VERSION),
        study: () => encodeStudy({ record, notes: studyNotes?.notes ?? [], goals: allGoals }),
      }}
      scroll={{
        top: () => analysisScroll.current,
        onScroll: (top) => {
          analysisScroll.current = top
        },
      }}
    />
  )

  return (
    <ViewerContext.Provider value={ctx}>
      {topBar}
      {notes}
      {foldError && (
        <p className="problem error">
          Stops at action {line[states.length - 1] + 1}: {foldError}
        </p>
      )}
      {lineShown && (
        <div className="line-bar">
          <span>
            Line: <strong>{lineShown.label}</strong>
          </span>
          <button type="button" className="primary" onClick={() => setLineShown(null)}>
            Back to the main line
          </button>
        </div>
      )}
      <div className={wide ? 'replay-body horizontal' : 'replay-body vertical'}>
        <div className="replay-stage">
          {questionPanel && !boardShown ? (
            questionPanel.content
          ) : (
            <Board
              bottom={bottom}
              onlyNamed={onlyNamed}
              caption={<Caption step={current} newGame={newGame} />}
            />
          )}
          <div className="replay-controls">
            <Timeline
              steps={steps}
              spans={spans}
              at={at}
              label={positionText}
              onSeek={seek}
              onKey={onKey}
              notes={lineView ? undefined : noteMarks}
              goals={lineView ? undefined : goalNodes}
              lineStart={lineStart}
            />
            <div className="replay-buttons">
              <ScrubButton
                label="Previous turn"
                keys="Shift + ←"
                shortcut="Shift+ArrowLeft"
                onClick={prevTurn}
                disabled={at === 0}
              >
                <Icon name="prevTurn" />
              </ScrubButton>
              <ScrubButton
                label="Previous action"
                keys="←"
                shortcut="ArrowLeft"
                onClick={() => seek(at - 1)}
                disabled={at === 0}
              >
                <Icon name="prev" />
              </ScrubButton>
              <ScrubButton
                label="Next action"
                keys="→"
                shortcut="ArrowRight"
                onClick={() => seek(at + 1)}
                disabled={at === last}
              >
                <Icon name="next" />
              </ScrubButton>
              <ScrubButton
                label="Next turn"
                keys="Shift + →"
                shortcut="Shift+ArrowRight"
                onClick={nextTurn}
                disabled={at === last}
              >
                <Icon name="nextTurn" />
              </ScrubButton>
              <span className="replay-position">
                <strong>{turnText}</strong>
                {result && ` · ${result}`}
                <span className="muted">
                  {' '}
                  · {at}/{last}
                </span>
              </span>
              {!wide && (
                <span className="sheet-buttons">
                  <button type="button" onClick={() => setLogOpen(true)}>
                    Log
                  </button>
                  <button type="button" onClick={() => setAnalysisSheet(true)}>
                    Analysis
                  </button>
                </span>
              )}
            </div>
          </div>
        </div>
        {wide && (
          <section className="replay-log" aria-label="Log and analysis">
            <div className="replay-tabs" role="tablist" aria-label="Log or analysis">
              {(['log', 'analysis'] as const).map((t) => (
                <button
                  key={t}
                  type="button"
                  role="tab"
                  id={`replay-tab-${t}`}
                  aria-selected={tab === t}
                  aria-controls="replay-tab-panel"
                  onClick={() => setTab(t)}
                >
                  {t === 'log' ? 'Log' : 'Analysis'}
                </button>
              ))}
            </div>
            <div
              className="replay-tab-panel"
              role="tabpanel"
              id="replay-tab-panel"
              aria-labelledby={`replay-tab-${tab}`}
            >
              {tab === 'log' ? log : analysis}
            </div>
          </section>
        )}
      </div>
      {!wide && logOpen && (
        <Dialog label="Log" className="log-sheet" onClose={() => setLogOpen(false)}>
          <h2>Log</h2>
          <Log
            steps={steps}
            at={at}
            start={start}
            onJump={(p) => {
              seek(p)
              setLogOpen(false)
            }}
            onBranch={goToNode}
            noteBook={noteBook || undefined}
            goalNodes={lineView ? undefined : goalNodes}
            onGoals={openGoals}
            lineStart={lineStart}
          />
        </Dialog>
      )}
      {!wide && analysisSheet && (
        <Dialog
          label="Analysis"
          className="log-sheet analysis-sheet"
          onClose={() => setAnalysisSheet(false)}
        >
          <h2>Analysis</h2>
          {analysis}
        </Dialog>
      )}
      {shownStack.map((s, i) => (
        <ShownDialog key={i} shown={s} onClose={() => setShownStack((st) => st.slice(0, i))} />
      ))}
    </ViewerContext.Provider>
  )
}

/** The state before any action of `nodes` (a line of `record`), then after each; stops at
 *  the first that fails. `both`: each player's projection, to show each side as its owner
 *  knew it. */
function foldLine(
  solver: Solver,
  record: GameRecord,
  nodes: number[],
  both: readonly [GameRecord, GameRecord] | null,
): { states: State[]; foldError: string | null } {
  const states: State[] = []
  const foldOf = (r: GameRecord, node?: number) =>
    node === undefined ? solver.fold({ ...r, nodes: [] }) : solver.fold(r, node)
  const stateAt = (node?: number) =>
    both ? bothPlayers(foldOf(both[0], node), foldOf(both[1], node)) : foldOf(record, node)
  try {
    states.push(stateAt())
    for (const node of nodes) states.push(stateAt(node))
    return { states, foldError: null }
  } catch (e) {
    return { states, foldError: (e as Error).message }
  }
}

type Tab = 'log' | 'analysis'
const TAB_KEY = 'porytools.replay.tab'

/** The wide view's last tab pick (a convenience: storage can be unavailable). */
function savedTab(): Tab | null {
  try {
    const t = localStorage.getItem(TAB_KEY)
    return t === 'log' || t === 'analysis' ? t : null
  } catch {
    return null
  }
}

function saveTab(tab: Tab) {
  try {
    localStorage.setItem(TAB_KEY, tab)
  } catch {
    // Not remembered.
  }
}

/** The card data with support and review, loaded the first time `open` turns true. */
function useSupportDb(open: boolean): CardDb | null {
  const [db, setDb] = useState<CardDb | null>(null)
  useEffect(() => {
    if (!open || db) return
    let live = true
    loadCardDbWithSupport().then(
      (d) => live && setDb(d),
      (e: unknown) => console.error('Card support data failed to load; no support marks', e),
    )
    return () => {
      live = false
    }
  }, [open, db])
  return db
}

interface QuestionPanelSpec {
  content: ReactNode
  highlight: { prints: Pick[] } | 'prizes'
}

/** The current action over the Stadium line, with any cards it only looked at or revealed. */
function Caption({ step, newGame }: { step: LogStep | null; newGame: boolean }) {
  const { db, show, focus } = useViewer()
  if (!step)
    return (
      <p className="caption-line muted">
        {newGame ? 'New game from your decklist.' : 'Start of the game: both decks shuffled.'}
      </p>
    )
  return (
    <>
      <p className="caption-line">
        {step.actor !== null && (
          <>
            <Player player={step.actor} />:{' '}
          </>
        )}
        <Text parts={step.text} />
      </p>
      {step.focus.seen.length > 0 && (
        <ul className="seen-strip" aria-label="Looked at or revealed">
          {step.focus.seen.map((s, i) => {
            const onBoard = s.id !== null && focus?.touched.has(s.id)
            return (
              <li key={i}>
                <button
                  type="button"
                  className={onBoard ? 'seen-card hit' : 'seen-card'}
                  aria-label={`${s.count > 1 ? `${s.count} × ` : ''}${cardName(db, s.print)}`}
                  onClick={() => show({ kind: 'closeUp', print: s.print })}
                >
                  <CardFace db={db} print={s.print} />
                  {s.count > 1 && <span className="count">×{s.count}</span>}
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </>
  )
}

/** Whether all of a player's cards are still in their deck. */
function nothingDealt(state: State, player: number): boolean {
  const p = state.players[player]
  return (
    !p.active &&
    [p.hand, p.bench, p.prizes, p.discard, p.lostZone, p.pending].every((zone) => zone.length === 0)
  )
}

/** Whether a card is where the board can show it as an option: in a Pokémon in play, or in
 *  the bottom player's hand. */
function isOnBoard(state: State, bottom: number, id: number): boolean {
  return state.players.some(
    (p, i) =>
      [p.active, ...p.bench].some((mon) => mon?.stack.includes(id)) ||
      (i === bottom && p.hand.includes(id)),
  )
}
