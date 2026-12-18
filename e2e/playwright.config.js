// Headless Chromium only (never Electron); `just e2e` runs this under `prlimit --core=1`.
// One worker: the flows share one lilithd and its single setup link, in order; the ui/
// sweep (overflow, scrollbars, native) shares one worker-scoped boot (rig/sweep.js).
import { defineConfig, devices } from '@playwright/test';
import { scratch } from './rig/boot.js';

// One scratch dir per run (workers re-read this file and inherit the env, so one mkdtemp).
process.env.E2E_DIR = scratch();

export default defineConfig({
  testDir: '.',
  testMatch: ['flows/**/*.spec.js', 'ui/**/*.spec.js'],
  globalSetup: './rig/global.js',
  workers: 1,
  fullyParallel: false,
  retries: 0,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: [['list']],
  outputDir: `${process.env.E2E_DIR}/results`, // fresh per run; Playwright clears only this
  use: {
    ...devices['Desktop Chrome'],
    headless: true,
    // Headless Chromium hides scrollbars by default; the ui/ scrollbar checks need real ones.
    launchOptions: { ignoreDefaultArgs: ['--hide-scrollbars'] },
    trace: 'off',
    video: 'off',
    screenshot: 'only-on-failure',
  },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }],
});
