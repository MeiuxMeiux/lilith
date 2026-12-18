// DS-45: skin motion preset in a real browser. The compiled skin sheet carries the preset as
// custom properties (lilith-skin tests/motion_preset.rs covers skin.toml -> sheet); here an
// init script adopts the same sheet so one Nocturne page can be re-motioned with no code
// change. The hero h1 gets the heading chain over the served text (no layout shift: CLS 0),
// a block's own text_fx is left alone, reduced motion keeps the plain heading, and nothing
// loads motion-preset when no chain is set. Nocturne only; no network.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Motion' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

const presetInit = ([heading, sub]) => {
  globalThis.__shift = 0;
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (!e.hadRecentInput) globalThis.__shift += e.value; })
    .observe({ type: 'layout-shift', buffered: true });
  if (!heading && !sub) return;
  const s = new CSSStyleSheet();
  s.replaceSync(`:root{--li-fx-heading:"${heading}";--li-fx-subheading:"${sub}"}`);
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, s];
};

async function visit(browser, base, preset, opts = {}) {
  const ctx = await browser.newContext({ reducedMotion: opts.reduce ? 'reduce' : 'no-preference' });
  const page = await ctx.newPage();
  const loaded = [];
  page.on('request', (r) => loaded.push(new URL(r.url()).pathname));
  await page.addInitScript(presetInit, preset);
  await page.goto(`${base}/motion`);
  await expect(page.locator('[data-island=textfx]').first()).toHaveAttribute('data-hydrated', '');
  return { ctx, page, loaded };
}

test('motion preset: tokens pick the heading chain, CLS 0, reduced = plain', async ({ browser }) => {
  const o = await owner(browser, 'motion', { stepped: true });
  try {
    await shellApi(o.page, 'put', '/admin/api/plugins/content', { enabled: true });
    await publish(o.page, 'motion', [
      { kind: 'hero', title: 'Nocturne opens at dusk', text: 'A quiet place for night owls.' },
      { kind: 'text_fx', text: 'Own effect', effect: 'glitch', seed: 3, level: 1 },
    ]);
    const hero = (p) => p.locator('.li-hero h1');

    await test.step('preset A: hero takes wipe+dust over the served text, own block untouched', async () => {
      const { ctx, page } = await visit(browser, o.base, ['wipe+dust', 'wipe']);
      const fx = page.locator('.li-hero li-textfx[data-preset]');
      await expect(fx).toHaveAttribute('effect', 'wipe+dust');
      await expect(fx.locator('canvas[aria-hidden=true]')).toHaveCount(1);
      await expect(hero(page)).toHaveText('Nocturne opens at dusk');
      await expect(page.locator('li-textfx[effect=glitch]:not([data-preset]) h1')).toHaveText('Own effect');
      await page.waitForTimeout(400);
      expect(await page.evaluate(() => globalThis.__shift)).toBeLessThanOrEqual(0.0);
      await ctx.close();
    });

    await test.step('preset B: same page re-motions with no code change', async () => {
      const { ctx, page } = await visit(browser, o.base, ['scramble', '']);
      await expect(page.locator('.li-hero li-textfx[data-preset]')).toHaveAttribute('effect', 'scramble');
      await ctx.close();
    });

    await test.step('reduced motion: plain heading, held final frame', async () => {
      const { ctx, page } = await visit(browser, o.base, ['wipe+dust', 'wipe'], { reduce: true });
      await page.waitForTimeout(300);
      await expect(page.locator('li-textfx[data-preset]')).toHaveCount(0);
      await expect(hero(page)).toBeVisible();
      await ctx.close();
    });

    await test.step('no preset: motion-preset is never fetched', async () => {
      const { ctx, page, loaded } = await visit(browser, o.base, ['', '']);
      await page.waitForTimeout(300);
      expect(loaded.filter((p) => p.endsWith('/motion-preset.js'))).toEqual([]);
      await ctx.close();
    });
  } finally {
    await o.close();
  }
});
