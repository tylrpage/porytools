import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach } from 'vitest'

// The page tests load the card data, a real record or the WASM; with every file running in
// parallel that can take longer than the default 1 s wait.
configure({ asyncUtilTimeout: 5000 })

afterEach(() => {
  cleanup()
})
