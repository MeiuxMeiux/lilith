// One mobile Lighthouse run for `lilith doctor web --lighthouse` (BETA-WEB-01).
// usage: node run.mjs <url> <report.json> <profile-dir>
// Why not the stock CLI: on WSL chrome-launcher makes its profile under the Windows
// %LOCALAPPDATA% and hands Linux Chrome a "C:\..." --user-data-dir, which lands as a stray
// relative dir in the cwd. Here the profile is the caller's own (absolute, Linux) dir, and
// the caller tidies it. CHROME_PATH picks the browser.
import fs from 'node:fs';
import { Launcher } from 'chrome-launcher';
import lighthouse from 'lighthouse';

const [url, out, profile] = process.argv.slice(2);
if (!url || !out || !profile) {
  console.error('usage: node run.mjs <url> <report.json> <profile-dir>');
  process.exit(2);
}
fs.mkdirSync(profile);

class Pinned extends Launcher {
  makeTmpDir() {
    return profile;
  }
  get flags() {
    return super.flags.map((f) => (f.startsWith('--user-data-dir=') ? `--user-data-dir=${profile}` : f));
  }
}

const chrome = new Pinned({
  chromePath: process.env.CHROME_PATH,
  userDataDir: profile,
  chromeFlags: ['--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage'],
});
let code = 0;
try {
  await chrome.launch();
  const r = await lighthouse(url, {
    port: chrome.port,
    output: 'json',
    logLevel: 'error',
    onlyCategories: ['performance', 'accessibility', 'best-practices', 'seo'],
  });
  if (!r) throw new Error('no result');
  fs.writeFileSync(out, r.report);
} catch (e) {
  console.error(`lighthouse: ${e.message}`);
  code = 1;
} finally {
  chrome.kill();
}
process.exit(code);
