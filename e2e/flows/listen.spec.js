// W6-06b: the Dantalion Listen page (/dantalion/listen) in a real browser at 360 and 1440:
// li-player plays a same-origin track from <data>/media/audio, li-viz loads the vendored
// Vizeiux lite under the page's own CSP ('unsafe-eval' on this page only), and the page has
// no horizontal overflow, no native controls and only themed scrollbars (rig/measure.js).
// Needs lilithd built with `--features dantalion` (`just e2e-listen`); skipped otherwise.
// Screenshots go to LISTEN_SHOTS (default: <run>/listen-shots). Fictional "Nocturne" only.
import fs from 'node:fs';
import path from 'node:path';
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

/** A short two-tone 16-bit mono WAV (generated, no third-party audio). */
function tone(seconds = 6, rate = 22050) {
  const n = seconds * rate;
  const b = Buffer.alloc(44 + n * 2);
  b.write('RIFF', 0); b.writeUInt32LE(36 + n * 2, 4); b.write('WAVEfmt ', 8);
  b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(rate, 24); b.writeUInt32LE(rate * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34);
  b.write('data', 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) {
    const t = i / rate;
    const v = 0.3 * Math.sin(2 * Math.PI * 220 * t) + 0.2 * Math.sin(2 * Math.PI * 331 * t) * Math.sin(Math.PI * t);
    b.writeInt16LE(Math.round(v * 32767), 44 + i * 2);
  }
  return b;
}

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

test('listen: player + viz, strict elsewhere, clean at 360 and 1440', async ({ browser }) => {
  const o = await owner(browser, 'listen', { stepped: true });
  const { page, base, dir } = o;
  const shots = process.env.LISTEN_SHOTS || path.join(path.dirname(dir), 'listen-shots');
  fs.mkdirSync(shots, { recursive: true });
  try {
    const { plugins } = await shellApi(page, 'get', '/admin/api/plugins');
    test.skip(!plugins.some((p) => p.id === 'dantalion'), 'lilithd built without --features dantalion');
    await shellApi(page, 'put', '/admin/api/plugins/dantalion', { enabled: true });
    const audio = path.join(dir, 'data', 'media', 'audio');
    fs.mkdirSync(audio, { recursive: true });
    fs.writeFileSync(path.join(audio, 'nocturne-dusk-tone.wav'), tone());
    fs.writeFileSync(path.join(audio, 'nocturne-late-tone.wav'), tone(4));

    const archive = await page.request.get(`${base}/p/dantalion`);
    expect(archive.headers()['content-security-policy']).not.toContain('unsafe-eval');
    const csp = [];
    page.on('console', (m) => /Content Security Policy/i.test(m.text()) && csp.push(m.text()));
    const rows = [];
    for (const width of [360, 1440]) {
      await page.setViewportSize({ width, height: width < 800 ? 780 : 900 });
      const res = await page.goto(`${base}/dantalion/listen`);
      expect(res.status()).toBe(200);
      expect(res.headers()['content-security-policy']).toContain("script-src 'self' 'unsafe-eval';");
      await page.waitForFunction(() => customElements.get('li-player') && customElements.get('li-viz'));
      const player = page.locator('li-player');
      await expect(player).toBeVisible();
      if (width === 360) {
        await player.getByRole('button', { name: /^play/i }).first().click();
        await page.waitForFunction(() => document.querySelector('li-viz')?.dataset.state, null, { timeout: 15_000 });
        await page.waitForTimeout(1500);
      }
      const viz = await page.locator('li-viz').getAttribute('data-state');
      const playing = await player.evaluate((el) => el.media && !el.media.paused && el.media.currentTime > 0);
      const m = await page.evaluate(measure, { panel: 'li-player' });
      // The page may not scroll at all (seen = 0): check the theme's scrollbar colours directly too.
      const themed = await page.evaluate(() => getComputedStyle(document.documentElement).scrollbarColor);
      rows.push({ width, viz, playing, themed, overflow: m.page, bars: m.bars, colors: m.colors, native: m.native, seen: m.seen });
      await page.screenshot({ path: path.join(shots, `listen-${width}.png`), fullPage: true });
      await page.goto(`${base}/p/dantalion`);
      await page.screenshot({ path: path.join(shots, `archive-${width}.png`), fullPage: true });
    }
    fs.writeFileSync(path.join(shots, 'listen-rows.json'), JSON.stringify({ rows, csp, errors: o.errors }, null, 2));
    for (const r of rows) {
      expect(r.overflow.html, `overflow at ${r.width}`).toBeLessThanOrEqual(0);
      expect(r.overflow.body, `overflow at ${r.width}`).toBeLessThanOrEqual(0);
      expect(r.native, `native controls at ${r.width}`).toEqual([]);
      expect(r.colors, `default scrollbar colours at ${r.width}`).toEqual([]);
      expect(r.bars, `bars for nothing at ${r.width}`).toEqual([]);
      expect(r.themed, `html scrollbar-color at ${r.width}`).not.toBe('auto');
    }
    expect(rows[0].playing, 'the same-origin track plays').toBe(true);
    expect(rows[0].viz, 'li-viz attached (Vizeiux lite under this page CSP)').toBe('on');
    expect(csp, 'no CSP violations').toEqual([]);
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});
