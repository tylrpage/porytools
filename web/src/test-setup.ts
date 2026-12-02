import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach } from 'vitest'

// The page tests load the card data, a real record or the WASM; with every file running in
// parallel that can take longer than the default 1 s wait.
configure({ asyncUtilTimeout: 5000 })

// Page tests drive one analysis worker (`FakeWorker` answers whole runs); the pool of many has
// its own tests (game/analysis.test.ts).
Object.defineProperty(navigator, 'hardwareConcurrency', { value: 1, configurable: true })

afterEach(() => {
  cleanup()
})
