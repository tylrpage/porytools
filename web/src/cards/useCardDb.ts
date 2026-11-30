import { useEffect, useState } from 'react'
import { type CardDb, loadCardDb, loadCardDbWithSupport } from './db.ts'

export type CardDbState =
  { status: 'loading' } | { status: 'ready'; db: CardDb } | { status: 'error'; message: string }

/**
 * Load the card database (fetched once and shared by every page). `support`: with each card's
 * support and review, for analysis and the test board.
 */
export function useCardDb({ support = false }: { support?: boolean } = {}): CardDbState {
  const [state, setState] = useState<CardDbState>({ status: 'loading' })
  useEffect(() => {
    let live = true
    ;(support ? loadCardDbWithSupport : loadCardDb)().then(
      (db) => live && setState({ status: 'ready', db }),
      (e: unknown) => live && setState({ status: 'error', message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [support])
  return state
}
