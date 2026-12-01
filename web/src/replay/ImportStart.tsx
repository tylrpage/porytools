// The replay page with nothing open: a PTCG Live log (with your decklist) to import, a new
// game from a decklist, or a Study (or game record) to open, side by side
// (docs/live-import.md, The flow; docs/replay-viewer.md, Getting in and out).
import { useEffect, useId, useRef, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import Problems from '../components/Problems.tsx'
import { parseDecklist, type Problem } from '../deck/parse.ts'
import { loadSaved } from '../deck/useDeckText.ts'
import { DECK_SIZE, validateDeck } from '../deck/validate.ts'
import { LIVE_SAMPLES, SAMPLES } from '../game/samples.ts'
import type { Solver } from '../game/solver.ts'
import type { Session } from './session.ts'
import { decodeStudy } from './study.ts'

const isRecordText = (text: string) => /"format"\s*:\s*"porytools-game"/.test(text)

export default function ImportStart({
  db,
  solver,
  onOpen,
  fromOdds = false,
}: {
  db: CardDb
  solver: Solver
  onOpen(session: Session): void
  /** Came from the odds page's Odds from here: New from a decklist is the one to use. */
  fromOdds?: boolean
}) {
  return (
    <div className="import-start">
      <LiveZone db={db} solver={solver} onOpen={onOpen} />
      <DecklistZone db={db} solver={solver} onOpen={onOpen} focus={fromOdds} />
      <StudyZone solver={solver} onOpen={onOpen} />
    </div>
  )
}

/** New from a decklist: a Study whose record is node 0 of a new game (setup odds start here). */
function DecklistZone({
  db,
  solver,
  onOpen,
  focus,
}: {
  db: CardDb
  solver: Solver
  onOpen(session: Session): void
  focus: boolean
}) {
  // The deck last typed on the deck or odds page.
  const [deck, setDeck] = useState(loadSaved)
  const [problems, setProblems] = useState<Problem[]>([])
  const id = useId()
  const open = useRef<HTMLButtonElement>(null)
  // From the odds page, Open is the next step: in view and ready to press.
  useEffect(() => {
    if (focus) open.current?.focus()
  }, [focus])

  const start = () => {
    const parsed = parseDecklist(deck, db)
    if (parsed.lines.length === 0 && parsed.problems.length === 0)
      return setProblems([error('Paste a decklist first.')])
    const rules = parsed.entries.length > 0 ? validateDeck(parsed.entries, db) : []
    const found = [...parsed.problems, ...rules]
    setProblems(found)
    // A game needs a deck it can deal: 60 cards with a Basic Pokémon. Other rules (copies,
    // legality) are shown, and the game uses the list as written.
    const total = parsed.entries.reduce((n, e) => n + e.count, 0)
    const hasBasic = parsed.entries.some(
      (e) => e.card.kind === 'pokemon' && e.card.stage === 'Basic',
    )
    const unreadable = parsed.problems.some((p) => p.severity === 'error')
    if (unreadable || total !== DECK_SIZE || !hasBasic) return
    const decklist = parsed.lines.map((l) => [l.printId, l.count] as [string, number])
    onOpen({ kind: 'study', study: { record: solver.newGame(db, decklist), notes: [], goals: [] } })
  }

  return (
    <section className="import-zone" aria-labelledby={`${id}-h`}>
      <div className="zone-head">
        <h2 id={`${id}-h`}>New from a decklist</h2>
      </div>
      <p className="muted small">
        A new game from your decklist, before the opening hand: ask how likely your setup is.
      </p>
      <textarea
        className="decklist-input"
        aria-label="Decklist"
        placeholder={'Paste a PTCG Live or Limitless decklist\nPokémon: 12\n4 Dreepy TWM 128\n…'}
        value={deck}
        onChange={(e) => {
          setDeck(e.target.value)
          setProblems([])
        }}
        rows={10}
        spellCheck={false}
      />
      <Problems problems={problems} />
      <div className="zone-actions">
        <button type="button" className="primary" ref={open} onClick={start}>
          Open
        </button>
      </div>
    </section>
  )
}

function LiveZone({
  db,
  solver,
  onOpen,
}: {
  db: CardDb
  solver: Solver
  onOpen(session: Session): void
}) {
  const [log, setLog] = useState('')
  const [deck, setDeck] = useState('')
  const [problems, setProblems] = useState<Problem[]>([])
  const id = useId()

  const start = () => {
    const found: Problem[] = []
    if (log.trim() === '') found.push(error('Paste a PTCG Live log first.'))
    else if (isRecordText(log))
      found.push(error('This is a game record: paste it under Paste a Study.'))
    else if (!solver.isLiveLog(log)) found.push(error("This doesn't look like a PTCG Live log."))
    const parsed = parseDecklist(deck, db)
    found.push(...parsed.problems.filter((p) => p.severity === 'error'))
    if (parsed.lines.length === 0)
      found.push(error('Add your decklist: the import needs it to tell your cards apart.'))
    setProblems(found)
    if (found.length === 0)
      onOpen({
        kind: 'import',
        log,
        deck,
        prizes: [],
        played: [],
        answers: [],
        stage: 'prints',
        at: 0,
      })
  }

  return (
    <section className="import-zone" aria-labelledby={`${id}-h`}>
      <div className="zone-head">
        <h2 id={`${id}-h`}>PTCG Live log</h2>
        <SampleSelect
          samples={LIVE_SAMPLES}
          onPick={(s) => {
            setLog(s.log)
            setDeck(s.deck)
            setProblems([])
          }}
        />
      </div>
      <p className="muted small">
        After a game, copy the log from PTCG Live and paste it here with the decklist you played.
        Questions follow for anything the log doesn&apos;t show.
      </p>
      <textarea
        className="decklist-input"
        aria-label="PTCG Live log"
        placeholder="Setup&#10;… drew 7 cards for the opening hand."
        value={log}
        onChange={(e) => setLog(e.target.value)}
        rows={10}
        spellCheck={false}
      />
      <label className="zone-label" htmlFor={`${id}-deck`}>
        Your decklist
      </label>
      <textarea
        id={`${id}-deck`}
        className="decklist-input"
        placeholder={
          'The decklist you played, as PTCG Live exports it\nPokémon: 12\n4 Dreepy TWM 128\n…'
        }
        value={deck}
        onChange={(e) => setDeck(e.target.value)}
        rows={8}
        spellCheck={false}
      />
      <Problems problems={problems} />
      <div className="zone-actions">
        <button type="button" className="primary" onClick={start}>
          Import
        </button>
      </div>
    </section>
  )
}

function StudyZone({ solver, onOpen }: { solver: Solver; onOpen(session: Session): void }) {
  const [text, setText] = useState('')
  const [problem, setProblem] = useState<string | null>(null)
  const id = useId()

  const open = () => {
    if (!isRecordText(text) && text.trim() !== '' && solver.isLiveLog(text))
      return setProblem('This is a PTCG Live log: paste it under PTCG Live log.')
    const decoded = decodeStudy(text)
    // The viewer reports anything wrong past this (a newer record version, broken actions).
    if ('error' in decoded) return setProblem(decoded.error)
    onOpen({ kind: 'study', study: decoded.study })
  }

  return (
    <section className="import-zone" aria-labelledby={`${id}-h`}>
      <div className="zone-head">
        <h2 id={`${id}-h`}>Paste a Study</h2>
        <SampleSelect
          samples={SAMPLES}
          onPick={(s) => {
            setText(s.json)
            setProblem(null)
          }}
        />
      </div>
      <p className="muted small">
        A Study code you copied earlier with Copy Study, or a porytools game record (JSON).
      </p>
      <textarea
        className="decklist-input"
        aria-label="Study"
        placeholder="Paste a Study code"
        value={text}
        onChange={(e) => {
          setText(e.target.value)
          setProblem(null)
        }}
        rows={10}
        spellCheck={false}
      />
      {problem && <p className="problem error">{problem}</p>}
      <div className="zone-actions">
        <button type="button" className="primary" onClick={open}>
          Open
        </button>
      </div>
    </section>
  )
}

/** A dropdown of samples: picking one loads it, and the dropdown goes back to "Sample…". */
function SampleSelect<S extends { name: string }>({
  samples,
  onPick,
}: {
  samples: S[]
  onPick(sample: S): void
}) {
  return (
    <select
      aria-label="Sample"
      value=""
      onChange={(e) => {
        const sample = samples[Number(e.target.value)]
        if (sample) onPick(sample)
      }}
    >
      <option value="" disabled>
        Sample…
      </option>
      {samples.map((s, i) => (
        <option key={s.name} value={i}>
          {s.name}
        </option>
      ))}
    </select>
  )
}

const error = (message: string): Problem => ({ severity: 'error', message })
