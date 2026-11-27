// The replay page with nothing open: a PTCG Live log (with your decklist) to import, or a
// game record to open, side by side, each with its own sample (docs/live-import.md, The flow).
import { useId, useState, type ChangeEvent } from 'react'
import type { CardDb } from '../cards/db.ts'
import Problems from '../components/Problems.tsx'
import { parseDecklist, type Problem } from '../deck/parse.ts'
import { loadSaved } from '../deck/useDeckText.ts'
import { LIVE_SAMPLES, SAMPLES } from '../game/samples.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { Session } from './session.ts'

const isRecordText = (text: string) => /"format"\s*:\s*"porytools-game"/.test(text)

export default function ImportStart({
  db,
  solver,
  onOpen,
}: {
  db: CardDb
  solver: Solver
  onOpen(session: Session): void
}) {
  return (
    <div className="import-start">
      <LiveZone db={db} solver={solver} onOpen={onOpen} />
      <RecordZone solver={solver} onOpen={onOpen} />
    </div>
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
  const [deck, setDeck] = useState(loadSaved)
  const [problems, setProblems] = useState<Problem[]>([])
  const id = useId()

  const start = () => {
    const found: Problem[] = []
    if (log.trim() === '') found.push(error('Paste a PTCG Live log first.'))
    else if (isRecordText(log))
      found.push(error('This is a game record: paste it under Game record.'))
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
        onPrizes: true,
        answers: [],
        at: 0,
        done: false,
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
        <FileButton label="Open a log file" accept=".txt,text/plain" onText={setLog} />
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

function RecordZone({ solver, onOpen }: { solver: Solver; onOpen(session: Session): void }) {
  const [json, setJson] = useState('')
  const [problem, setProblem] = useState<string | null>(null)
  const id = useId()

  const open = () => {
    if (json.trim() === '') return setProblem('Paste a game record first.')
    if (!isRecordText(json) && solver.isLiveLog(json))
      return setProblem('This is a PTCG Live log: paste it under PTCG Live log.')
    // The viewer reports anything wrong past this (a newer version, broken actions).
    try {
      if ((JSON.parse(json) as GameRecord).format !== 'porytools-game')
        return setProblem('Not a game record: no "format": "porytools-game".')
    } catch (e) {
      return setProblem(`Not a game record: ${(e as Error).message}`)
    }
    onOpen({ kind: 'record', json })
  }

  return (
    <section className="import-zone" aria-labelledby={`${id}-h`}>
      <div className="zone-head">
        <h2 id={`${id}-h`}>Game record</h2>
        <SampleSelect
          samples={SAMPLES}
          onPick={(s) => {
            setJson(s.json)
            setProblem(null)
          }}
        />
        <FileButton label="Open a record file" accept=".json,application/json" onText={setJson} />
      </div>
      <p className="muted small">A porytools game record (JSON), e.g. one you copied earlier.</p>
      <textarea
        className="decklist-input"
        aria-label="Game record"
        value={json}
        onChange={(e) => {
          setJson(e.target.value)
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

/** A button that reads a chosen file's text. */
function FileButton({
  label,
  accept,
  onText,
}: {
  label: string
  accept: string
  onText(text: string): void
}) {
  const onChange = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (file) void file.text().then(onText)
  }
  return (
    <label className="file-button">
      {label}
      <input type="file" accept={accept} className="visually-hidden" onChange={onChange} />
    </label>
  )
}

const error = (message: string): Problem => ({ severity: 'error', message })
