// The Live log import for one step of the import flow, run by the import runner (off the main
// thread in the browser, `importRunner` in game/solver.ts).
import { useEffect, useMemo, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import type { ImportInput, ImportResult, ImportRunner, PrizeQuestion } from '../game/solver.ts'

/** A finished import, and the input it was for (`key`). */
export interface Imported {
  key: string
  result: ImportResult
  /** Asked for only on the prize step. */
  prizeQuestion: PrizeQuestion | null
}

export interface ImportStatus {
  /** The latest finished import: for the current input if `busy` is false, else an older one
   *  (or none yet). */
  done: Imported | null
  busy: boolean
  error: string | null
}

/** Imports `log` with `input` (and asks the prize question if `withPrizes`), again only when
 *  the input's contents change, not on every new object. With no `input`, does nothing. */
export function useImport(
  runner: ImportRunner,
  log: string,
  db: CardDb,
  input: ImportInput | null,
  withPrizes: boolean,
): ImportStatus {
  const key = input ? JSON.stringify([input, withPrizes]) : ''
  const { sync } = runner
  // Without a worker (tests): right away, while rendering.
  const now = useMemo((): Imported | null => {
    if (!sync || !key) return null
    const asked = JSON.parse(key) as [ImportInput, boolean]
    return {
      key,
      result: sync.importLive(log, db, asked[0]),
      prizeQuestion: asked[1] ? sync.prizeQuestion(log, db, asked[0]) : null,
    }
  }, [sync, log, db, key])

  const [later, setLater] = useState<Imported | null>(null)
  const [error, setError] = useState<{ key: string; message: string } | null>(null)
  useEffect(() => {
    if (sync || !key) return
    let live = true
    const asked = JSON.parse(key) as [ImportInput, boolean]
    Promise.all([
      runner.importLive(log, db, asked[0]),
      asked[1] ? runner.prizeQuestion(log, db, asked[0]) : null,
    ]).then(
      ([result, prizeQuestion]) => live && setLater({ key, result, prizeQuestion }),
      (e: unknown) => live && setError({ key, message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [runner, sync, log, db, key])

  if (now) return { done: now, busy: false, error: null }
  if (!key) return { done: null, busy: false, error: null }
  const failed = error?.key === key ? error.message : null
  return { done: later, busy: later?.key !== key && !failed, error: failed }
}
