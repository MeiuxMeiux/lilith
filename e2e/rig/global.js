// Playwright globalSetup: one lilithd for the run; workers inherit E2E_BASE/E2E_SETUP.
// The returned teardown stops lilithd and leaves its temp dir in place (no-wipe rule).
import { boot } from './boot.js';

export default async function globalSetup() {
  const s = await boot();
  process.env.E2E_BASE = s.base;
  process.env.E2E_SETUP = s.setupLink;
  console.log(`e2e: lilithd ${s.base} data ${s.dir}`);
  return s.stop;
}
