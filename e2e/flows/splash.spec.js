// REL-13: the splash islands in a real browser (depth-hero, faces-fan, pantheon, product-box,
// proof-strip: splash-fix-1),
// on a page shaped like instance/splash/pages/home.toml. At 360, 390 and 1440 px: every island
// hydrates, no page overflow, no native control, no CSP report, no other origin; at 390 the
// fan is one snap row (each pane readable, the row inside the viewport). Reduced motion: still frames
// (no sheen, no idle turn, the flat row), screenshot kept in the run dir.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Splash' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

const ISLANDS = ['depth-hero', 'proof-strip', 'faces-fan', 'product-box'];
// The real generated facts (instance/splash/facts.sh), served same-origin as the splash server does.
const FACTS = readFileSync(path.resolve(import.meta.dirname, '../../instance/splash/facts.json'), 'utf8');
const CODE = 'lilith new nocturne \\\n  --profile full \\\n  --skin vesper';
const BLOCKS = [
  { kind: 'plugin', name: 'depth-hero', text: 'Nocturne opens at dusk.' },
  { kind: 'hero', title: 'One command, one complete product', text: 'Site, admin, desktop app.' },
  { kind: 'plugin', name: 'proof-strip', text: 'Measured on the day of the build.' },
  { kind: 'plugin', name: 'faces-fan', text: 'Five faces from one repo.' },
  { kind: 'code', lang: 'sh', code: CODE },
  { kind: 'plugin', name: 'pantheon', text: 'Every product is born with its guards.' },
  { kind: 'plugin', name: 'product-box', text: 'Linux installers today.' },
  { kind: 'links', title: 'Downloads', items: [{ label: 'Downloads and checksums', href: '/downloads' }] },
];

async function visit(browser, o, width, reduce = false, facts = true) {
  const ctx = await browser.newContext({ viewport: { width, height: 900 }, reducedMotion: reduce ? 'reduce' : 'no-preference' });
  const page = await ctx.newPage();
  if (facts) await page.route('**/facts.json', (r) => r.fulfill({ contentType: 'application/json', body: FACTS }));
  const seen = { csp: [], other: [] };
  page.on('console', (m) => /Content.Security.Policy/i.test(m.text()) && seen.csp.push(m.text()));
  page.on('request', (r) => new URL(r.url()).origin !== new URL(o.base).origin && seen.other.push(r.url()));
  await page.goto(`${o.base}/splash`);
  for (const name of ISLANDS) {
    const el = page.locator(`[data-island="${name}"]`);
    await el.scrollIntoViewIfNeeded();
    await expect(el, `${name} at ${width}`).toHaveAttribute('data-hydrated', '');
  }
  await page.evaluate(() => scrollTo(0, 0));
  return { ctx, page, seen };
}

test('splash islands: 360, 390 and 1440, no overflow, snap-row fan, reduced-motion stills', async ({ browser }) => {
  const o = await owner(browser, 'splash', { stepped: true });
  try {
    await shellApi(o.page, 'put', '/admin/api/plugins/content', { enabled: true });
    await publish(o.page, 'splash', BLOCKS);

    for (const width of [360, 390, 1440]) {
      await test.step(`${width} px`, async () => {
        const { ctx, page, seen } = await visit(browser, o, width);
        const m = await page.evaluate(measure, { panel: null });
        expect(m.page.html, `overflow at ${width}: ${JSON.stringify(m.page.culprits)}`).toBeLessThanOrEqual(0);
        expect(m.page.body, `overflow at ${width}`).toBeLessThanOrEqual(0);
        expect(m.native, `native controls at ${width}`).toEqual([]);
        const panes = await page.locator('.ff-pane').evaluateAll((ps) => ps.map((p) => p.getBoundingClientRect().toJSON()));
        expect(panes.length).toBe(5);
        const row = await page.locator('.ff-fan').evaluate((u) => ({ ...u.getBoundingClientRect().toJSON(),
          sw: u.scrollWidth, cw: u.clientWidth, snap: getComputedStyle(u).scrollSnapType }));
        expect(row.left, `fan inside at ${width}`).toBeGreaterThanOrEqual(0);
        expect(row.right, `fan inside at ${width}`).toBeLessThanOrEqual(width);
        for (const r of panes) {
          if (width < 1000) expect(r.width, `readable snap pane at ${width}`).toBeGreaterThan(width * 0.6);
          else expect([r.left >= 0, r.right <= width], `pane inside at ${width}`).toEqual([true, true]);
          expect(r.width / r.height, `16:10 tile + caption at ${width}`).toBeGreaterThan(1.1);
        }
        if (width < 1000) expect([row.sw > row.cw, row.snap], `snap row at ${width}`).toEqual([true, 'x mandatory']);
        await expect(page.locator('.dh-scene .dh-plane')).toHaveCount(5);
        await expect(page.locator('.pb-face')).toHaveCount(6);
        await expect(page.locator('[data-island=pantheon]')).toHaveText('Every product is born with its guards.');
        const code = await page.locator('pre.li-code').evaluate((p) => [p.scrollWidth, p.clientWidth]);
        expect(code[0], `lilith new line scrolls sideways at ${width}`).toBeLessThanOrEqual(code[1]);
        await expect(page.locator('[data-island=proof-strip]')).toHaveAttribute('data-state', 'measured');
        await expect(page.locator('.ps-row li').first()).toContainText(String(JSON.parse(FACTS).skins));
        expect(seen.csp, `CSP at ${width}`).toEqual([]);
        expect(seen.other, `other origins at ${width}`).toEqual([]);
        await ctx.close();
      });
    }

    await test.step('reduced motion: still frames', async () => {
      const { ctx, page } = await visit(browser, o, 390, true, false);
      await expect(page.locator('[data-island=proof-strip]'), 'no facts: served text').toHaveText('Measured on the day of the build.');
      await expect(page.locator('[data-island=depth-hero]')).not.toHaveClass(/dh-move/);
      await expect(page.locator('[data-island=product-box]')).not.toHaveClass(/pb-spin/);
      await expect(page.locator('[data-island=faces-fan]')).toHaveClass(/ff-still/);
      await page.screenshot({ path: path.join(process.env.E2E_DIR, 'splash-reduced-390.png'), fullPage: true });
      await ctx.close();
    });
  } finally {
    await o.close?.();
  }
});
