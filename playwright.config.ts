import { defineConfig } from 'playwright/test'

export default defineConfig({
  testDir: 'screens',
  timeout: 20_000,
  expect: { timeout: 6_000 },
  fullyParallel: true,
  use: { viewport: { width: 1440, height: 900 }, permissions: ['clipboard-read', 'clipboard-write'], launchOptions: { args: ['--site-per-process'] } },
})
