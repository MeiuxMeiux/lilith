// DOGFOOD-14: config for the `just dogfood --admin` stage only. No globalSetup: the server is
// the generated Nocturne product that scripts/dogfood.sh already booted with --dev on loopback
// (DOGFOOD_BASE, DOGFOOD_SETUP). Results go under the dogfood temp dir (DOGFOOD_OUT).
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: '.',
  testMatch: ['dogfood_admin.spec.js'],
  workers: 1,
  retries: 0,
  timeout: 90_000,
  expect: { timeout: 10_000 },
  reporter: [['line']],
  outputDir: `${process.env.DOGFOOD_OUT ?? '/nonexistent'}/results`,
  use: { ...devices['Desktop Chrome'], headless: true, trace: 'off', video: 'off', screenshot: 'only-on-failure' },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }],
});
