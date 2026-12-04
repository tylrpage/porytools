// Writes the review sheet (`sheet.ts`) for every card whose effect is still a draft in
// `public/data/card-support.json` (run `cargo test` first so it's current), to open in a
// browser. The sheet isn't committed.
//
//   npm run review-sheet [-- <out.html>]
//
// The page defaults to `review-sheet.html` at the repo's root.
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { CardData } from '../../src/cards/types.ts'
import { cardFile, type CardFile, sheet } from './sheet.ts'

const root = join(dirname(fileURLToPath(import.meta.url)), '../../..')
const read = (path: string) => readFileSync(join(root, path), 'utf8')

const support = JSON.parse(read('web/public/data/card-support.json')) as {
  cards: Record<string, { review?: string }>
}
const drafts = Object.entries(support.cards)
  .filter(([, s]) => s.review === 'draft')
  .map(([print]) => print)
  .sort()
const data = JSON.parse(read('web/public/data/cards.json')) as CardData

const cardsDir = join(root, 'solver/src/cards')
const files: CardFile[] = readdirSync(cardsDir)
  .filter((set) => set !== 'test_only' && statSync(join(cardsDir, set)).isDirectory())
  .flatMap((set) =>
    readdirSync(join(cardsDir, set)).map((f) =>
      cardFile(readFileSync(join(cardsDir, set, f), 'utf8')),
    ),
  )
  .filter((f): f is CardFile => f !== undefined)

const out = resolve(process.argv[2] ?? join(root, 'review-sheet.html'))
writeFileSync(out, sheet(drafts, data.cards, files))
console.log(`${drafts.length} draft cards: ${out}`)
