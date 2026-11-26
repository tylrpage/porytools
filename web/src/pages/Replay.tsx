// The replay viewer: load a game record and step through it on a picture of the table, with
// the log beside or behind it and a timeline. Design: docs/replay-viewer.md. Loaded lazily
// (App.tsx), so only this page downloads the WASM solver.
import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import type { CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import { lineThrough, playerName } from '../game/replay.ts'
import { parseDecklist } from '../deck/parse.ts'
import {
  loadSolver,
  type GameRecord,
  type ImportResult,
  type RecordError,
  type Solver,
  type State,
} from '../game/solver.ts'
import type { Answer } from '../game/types/Answer'
import type { ChoiceKey } from '../game/types/ChoiceKey'
import type { Pick } from '../game/types/Pick'
import type { Viewer as Seen } from '../game/types/Viewer'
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
import PrizeDialog from '../replay/PrizeDialog.tsx'
import { OptionsDialog, QuestionBanner, type Asking, type BannerStep } from '../replay/Question.tsx'
import ScrubButton from '../replay/ScrubButton.tsx'
import { anonymizeLog, loadSession, saveSession, type Session } from '../replay/session.ts'
import ShownDialog from '../replay/ShownDialog.tsx'
import { buildSteps, cardName, turnSpans, type LogStep } from '../replay/steps.ts'
import { FlagTag, Player, Text } from '../replay/Text.tsx'
import Timeline from '../replay/Timeline.tsx'
import { useLatest, useWide } from '../replay/hooks.ts'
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

function parseRecord(text: string, solver: Solver): Parsed {
  try {
    const record = JSON.parse(text) as GameRecord
    return { record, errors: solver.check(record) }
  } catch (e) {
    return { error: (e as Error).message }
  }
}

/** The session (docs/live-import.md): nothing open, a record, or an import. */
function Loader({ db, solver }: { db: CardDb; solver: Solver }) {
  const [session, setSessionState] = useState<Session | null>(loadSession)
  const [confirming, setConfirming] = useState(false)
  const setSession = useCallback((s: Session | null) => {
    setSessionState(s)
    saveSession(s)
  }, [])
  const startOver = () => setConfirming(true)

  let body: ReactNode
  if (!session) body = <ImportStart db={db} solver={solver} onOpen={setSession} />
  else if (session.kind === 'record')
    body = (
      <RecordSession key={session.json} db={db} solver={solver} json={session.json}>
        <button type="button" onClick={startOver}>
          Start over
        </button>
      </RecordSession>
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
        <Dialog label="Start over" className="confirm" onClose={() => setConfirming(false)}>
          <h2>Start over?</h2>
          <p>This closes the game you have open. Only one is kept for now.</p>
          <div className="paste-actions">
            <button type="button" onClick={() => setConfirming(false)}>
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

function RecordSession({
  db,
  solver,
  json,
  children,
}: {
  db: CardDb
  solver: Solver
  json: string
  /** The session's own buttons (Start over). */
  children: ReactNode
}) {
  const parsed = useMemo(() => parseRecord(json, solver), [json, solver])
  if ('error' in parsed)
    return (
      <>
        <div className="replay-toolbar">{children}</div>
        <p className="problem error">Not a game record: {parsed.error}</p>
      </>
    )
  const tools = (
    <>
      {children}
      {parsed.errors.length > 0 && <Problems errors={parsed.errors} />}
    </>
  )
  return <Viewer db={db} solver={solver} record={parsed.record} tools={tools} />
}

type ImportState = Extract<Session, { kind: 'import' }>

const sameKey = (a: ChoiceKey, b: ChoiceKey) => a.line === b.line && a.slot === b.slot

/** A Live log import: the prize question, the other questions one at a time, then the
 *  finished record. */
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
  const { log, deck, prizes, onPrizes, answers, at, done } = session
  const [reporting, setReporting] = useState(false)
  const [prizesOpen, setPrizesOpen] = useState(true)
  const decklist = useMemo(
    () => parseDecklist(deck, db).lines.map((l) => [l.printId, l.count] as [string, number]),
    [deck, db],
  )
  // Asked first, with no answers yet; the prizes you took don't depend on the answers.
  const prizeQuestion = useMemo(
    () => solver.prizeQuestion(log, db, { decklist, prizes, answers: [] }),
    [solver, log, db, decklist, prizes],
  )
  const asksPrizes = prizeQuestion.taken.length < 6
  const showPrizes = asksPrizes && onPrizes && !done
  // Answers before the question shown are fixed; the importer asks the rest.
  const fixed = useMemo(
    () => (done ? answers : answers.slice(0, showPrizes ? 0 : at)),
    [answers, at, done, showPrizes],
  )
  const result = useMemo(
    () => solver.importLive(log, db, { decklist, prizes, answers: fixed }),
    [solver, log, db, decklist, prizes, fixed],
  )

  const question = done || showPrizes ? undefined : result.questions[0]
  const first = asksPrizes ? 1 : 0
  const where = showPrizes
    ? 'At the prize question'
    : question
      ? `At question ${first + at + 1}: ${question.prompt} (line ${question.key.line}: "${question.text}")`
      : 'After the import finished'
  const report = reporting && (
    <ReportDialog
      text={(note) => bugReportText(session, result, where, note)}
      onClose={() => setReporting(false)}
    />
  )
  const stopNote = result.stop && (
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
  const banner = {
    startOver: onStartOver,
    report: () => setReporting(true),
  }

  if (showPrizes) {
    // The board stops just after the prizes are set.
    const setPrizes = result.record.nodes.findLastIndex((n) => n.action.type === 'setPrizes')
    const step: BannerStep = {
      ...banner,
      prompt: 'What were your prize cards?',
      index: 0,
      count: 1 + result.questions.length,
      ready: true,
      back: () => {},
      next: () =>
        onChange(
          result.questions.length === 0
            ? { ...session, onPrizes: false, answers: [], done: true }
            : { ...session, onPrizes: false, at: 0 },
        ),
      showOptions: { label: 'Show prizes', open: () => setPrizesOpen(true) },
    }
    return (
      <>
        <Viewer
          key="prizes"
          db={db}
          solver={solver}
          record={result.record}
          tools={null}
          step={step}
          stopAt={setPrizes < 0 ? undefined : setPrizes + 1}
          notes={stopNote}
        >
          {prizesOpen && (
            <PrizeDialog
              question={prizeQuestion}
              filled={prizes}
              onChange={(p) => onChange({ ...session, prizes: p })}
              onHide={() => setPrizesOpen(false)}
              onReport={() => setReporting(true)}
            />
          )}
        </Viewer>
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
    const count = at + result.questions.length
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
      index: first + at,
      count: first + count,
      ready: picked !== null,
      back: () => onChange(at === 0 ? { ...session, onPrizes: true } : { ...session, at: at - 1 }),
      // Answers past the last question no longer apply.
      next: () =>
        onChange(
          at === count - 1
            ? { ...session, answers: answers.slice(0, at + 1), done: true }
            : { ...session, at: at + 1 },
        ),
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

  const tools = (
    <>
      <CopyButton label="Copy record" text={() => JSON.stringify(result.record, null, 2)} />
      {(answers.length > 0 || asksPrizes) && (
        <button
          type="button"
          onClick={() =>
            onChange(
              answers.length > 0
                ? { ...session, done: false, at: answers.length - 1 }
                : { ...session, done: false, onPrizes: true },
            )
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
      />
      {report}
    </>
  )
}

const ISSUES_URL = 'https://github.com/tylrpage/porytools/issues/new'

/** Report a problem: what went wrong in your words, then a bug report to copy into a
 *  GitHub issue. Reachable from every import step (docs/live-import.md). */
function ReportDialog({ text, onClose }: { text(note: string): string; onClose(): void }) {
  const [note, setNote] = useState('')
  return (
    <Dialog label="Report a problem" className="paste" onClose={onClose}>
      <h2>Report a problem</h2>
      <p className="muted small">
        Say what went wrong (e.g. &ldquo;my prize was Switch, but it isn&apos;t offered&rdquo;). The
        report adds your log with both usernames replaced, your decklist, your answers so far and
        the site version. Copy it, then paste it into a new GitHub issue.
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
        <a className="button-link" href={ISSUES_URL} target="_blank" rel="noreferrer">
          Open a GitHub issue
        </a>
      </div>
    </Dialog>
  )
}

/** Markdown for a GitHub issue. */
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
  notes,
  children,
}: {
  db: CardDb
  solver: Solver
  record: GameRecord
  tools: ReactNode
  /** An import step: its banner replaces the toolbar. */
  step?: BannerStep
  /** A card question, answered on the board or in the options dialog. */
  asking?: Asking
  /** The game stops just before this node (later picks may still change) and opens there. */
  stopAt?: number
  /** Shown above the board. */
  notes?: ReactNode
  /** Dialogs that use the viewer (the prize question). */
  children?: ReactNode
}) {
  const wide = useWide()
  // All-seeing records can be shown as either player saw them.
  const [view, setView] = useState<Seen>(record.viewpoint)
  // The line shown runs through `tip` (undefined: the main line); `pos` is how many of its
  // actions have happened.
  const [tip, setTip] = useState<number | undefined>(undefined)
  // A question opens on the board just before its action (`at` is clamped to that).
  const [pos, setPos] = useState(stopAt === undefined ? 0 : Number.MAX_SAFE_INTEGER)
  const [shownStack, setShownStack] = useState<Shown[]>([])
  const [logOpen, setLogOpen] = useState(false)
  const [optionsOpen, setOptionsOpen] = useState(true)

  const shown = useMemo(
    () => (view === record.viewpoint || view === 'all' ? record : solver.project(record, view)),
    [record, view, solver],
  )
  const line = useMemo(() => {
    const full = lineThrough(shown, tip)
    const end = stopAt === undefined ? -1 : full.indexOf(stopAt)
    return end < 0 ? full : full.slice(0, end)
  }, [shown, tip, stopAt])

  // The state before any action, then after each one; stops at the first action that fails.
  const { states, foldError } = useMemo(() => {
    const states: State[] = []
    try {
      states.push(solver.fold({ ...shown, nodes: [] }))
      for (const node of line) states.push(solver.fold(shown, node))
      return { states, foldError: null }
    } catch (e) {
      return { states, foldError: (e as Error).message }
    }
  }, [shown, line, solver])

  const steps = useMemo(() => buildSteps(db, shown, line, states), [db, shown, line, states])
  const spans = useMemo(() => turnSpans(steps), [steps])

  const last = states.length - 1
  const at = Math.max(0, Math.min(pos, last))
  const state = states[at] as State | undefined
  const current = at > 0 ? steps[at - 1] : null
  // The bottom player: the record's viewpoint, or Player 1 for an all-seeing one.
  const bottom = shown.viewpoint === 'all' ? 0 : shown.viewpoint

  const goToNode = (node: number) => {
    setTip(node)
    setPos(lineThrough(shown, node).indexOf(node) + 1)
  }

  const spanIndex = spans.findIndex((s) => at >= s.from && at <= s.to)
  const prevTurn = () => {
    const s = spans[spanIndex]
    setPos(at > s.from || spanIndex === 0 ? s.from : spans[spanIndex - 1].from)
  }
  const nextTurn = () => setPos(spans[spanIndex + 1]?.from ?? last)

  const onKey = (e: KeyboardEvent | globalThis.KeyboardEvent) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return
    const key = e.key
    if (key === 'ArrowLeft') (e.shiftKey ? prevTurn : () => setPos(at - 1))()
    else if (key === 'ArrowRight') (e.shiftKey ? nextTurn : () => setPos(at + 1))()
    else if (key === 'Home') setPos(0)
    else if (key === 'End') setPos(last)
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
  const name = useCallback((p: number) => playerName(shown.viewpoint, p), [shown.viewpoint])
  const show = useCallback((s: Shown) => setShownStack((st) => [...st, s]), [])
  const closeShown = useCallback(() => setShownStack([]), [])

  const confirm = (pick: Pick) => {
    asking?.confirm(pick)
    setShownStack([])
    setOptionsOpen(false)
  }
  // Card instances that are all on the board are picked there; anything else in a dialog.
  const onBoard =
    asking !== undefined &&
    state !== undefined &&
    asking.question.options.every((o) => typeof o === 'number' && isOnBoard(state, bottom, o))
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
        db,
        state,
        // The options' outlines are the only highlight while picking.
        focus: boardPick ? null : (current?.focus ?? null),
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
        <option value="all">Everyone</option>
        <option value="0">Player 1</option>
        <option value="1">Player 2</option>
      </select>
    </label>
  )

  const topBar = step ? (
    <QuestionBanner
      step={
        asking && !onBoard
          ? { ...step, showOptions: { label: 'Show options', open: () => setOptionsOpen(true) } }
          : step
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

  const log = <Log steps={steps} at={at} onJump={setPos} onBranch={goToNode} />

  return (
    <ViewerContext.Provider value={ctx}>
      {topBar}
      {notes}
      {foldError && (
        <p className="problem error">
          Stops at action {line[states.length - 1] + 1}: {foldError}
        </p>
      )}
      <div className={wide ? 'replay-body horizontal' : 'replay-body vertical'}>
        <div className="replay-stage">
          <Board bottom={bottom} caption={<Caption step={current} />} />
          <div className="replay-controls">
            <Timeline
              steps={steps}
              spans={spans}
              at={at}
              label={positionText}
              onSeek={setPos}
              onKey={onKey}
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
                onClick={() => setPos(at - 1)}
                disabled={at === 0}
              >
                <Icon name="prev" />
              </ScrubButton>
              <ScrubButton
                label="Next action"
                keys="→"
                shortcut="ArrowRight"
                onClick={() => setPos(at + 1)}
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
                <button type="button" className="log-button" onClick={() => setLogOpen(true)}>
                  Log
                </button>
              )}
            </div>
          </div>
        </div>
        {wide && (
          <section className="replay-log" aria-label="Log">
            {log}
          </section>
        )}
      </div>
      {!wide && logOpen && (
        <Dialog label="Log" className="log-sheet" onClose={() => setLogOpen(false)}>
          <h2>Log</h2>
          <Log
            steps={steps}
            at={at}
            onJump={(p) => {
              setPos(p)
              setLogOpen(false)
            }}
            onBranch={goToNode}
          />
        </Dialog>
      )}
      {asking && !onBoard && optionsOpen && (
        <OptionsDialog
          asking={{ ...asking, confirm }}
          onReport={step?.report ?? (() => {})}
          printOf={(pick) => (typeof pick === 'string' ? pick : (state.cards[pick]?.card ?? null))}
          onHide={() => setOptionsOpen(false)}
        />
      )}
      {children}
      {shownStack.map((s, i) => (
        <ShownDialog key={i} shown={s} onClose={() => setShownStack((st) => st.slice(0, i))} />
      ))}
    </ViewerContext.Provider>
  )
}

/** The current action over the Stadium line, with any cards it only looked at or revealed. */
function Caption({ step }: { step: LogStep | null }) {
  const { db, show, focus } = useViewer()
  if (!step) return <p className="caption-line muted">Start of the game: both decks shuffled.</p>
  return (
    <>
      <p className="caption-line">
        {step.actor !== null && (
          <>
            <Player player={step.actor} />:{' '}
          </>
        )}
        <Text parts={step.text} /> <FlagTag flag={step.flag} />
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

/** Whether a card is where the board can show it as an option: in a Pokémon in play, or in
 *  the bottom player's hand. */
function isOnBoard(state: State, bottom: number, id: number): boolean {
  return state.players.some(
    (p, i) =>
      [p.active, ...p.bench].some((mon) => mon?.stack.includes(id)) ||
      (i === bottom && p.hand.includes(id)),
  )
}
