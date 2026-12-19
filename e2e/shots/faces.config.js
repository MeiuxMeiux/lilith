// REL2-B L-04: config for `just shots faces` only (not part of `just e2e`). No globalSetup:
// faces.js boots its own scratch lilithd sites. PNGs + faces.json go to SHOTS_OUT.
import { defineConfig, devices } from '@playwright/test';
import { scratch } from '../rig/boot.js';

process.env.E2E_DIR ??= scratch();

export default defineConfig({
  testDir: '.',
  testMatch: ['faces.js'],
  workers: 1,
  retries: 0,
  timeout: 300_000,
  expect: { timeout: 15_000 },
  reporter: [['line']],
  outputDir: `${process.env.E2E_DIR}/results`,
  use: { ...devices['Desktop Chrome'], headless: true, trace: 'off', video: 'off', screenshot: 'off' },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }],
});
