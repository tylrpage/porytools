/// <reference types="vitest/config" />
import react from '@vitejs/plugin-react'
import { execSync } from 'node:child_process'
import { defineConfig, searchForWorkspaceRoot } from 'vite'

// The site version for bug reports: Cloudflare Pages names the commit; locally, ask git.
function commit(): string {
  const sha = process.env.CF_PAGES_COMMIT_SHA
  if (sha) return sha.slice(0, 7)
  try {
    return execSync('git rev-parse --short HEAD', { encoding: 'utf8' }).trim()
  } catch {
    return 'unknown'
  }
}

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  define: { __COMMIT__: JSON.stringify(commit()) },
  // The solver's .wasm (src/game/wasm) is a plain asset; tests import it with `?inline`.
  assetsInclude: ['**/*.wasm'],
  // The import worker (game/importWorker.ts) loads the solver's ES module glue.
  worker: { format: 'es' },
  // Listen on the LAN too, so phones on the same Wi-Fi can open the dev/preview server.
  server: {
    host: true,
    // Re-read a changed file only once its size has held steady for 100 ms. On Windows a save
    // can empty the file before writing it, and an edit plus the Prettier hook save twice in
    // a row; reading in that gap once cached a blank module and broke every page until restart.
    watch: { awaitWriteFinish: { stabilityThreshold: 100, pollInterval: 25 } },
    // The default (this folder) plus the Rust test fixtures and the test decklists, which the
    // solver tests import (never bundled into the site).
    fs: {
      allow: [searchForWorkspaceRoot(process.cwd()), '../solver/tests/fixtures', '../data'],
    },
  },
  preview: { host: true },
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test-setup.ts'],
    testTimeout: 20000,
  },
})
