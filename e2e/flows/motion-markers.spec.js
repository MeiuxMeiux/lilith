// DS-80: the renderer emits the motion islands, so the skin's set rows play. Every page:
// <html data-island=motion-transition> (cross-document View Transition rule adopted),
// <main data-island=motion-reveal> (off-screen children and [data-reveal] rows rise in once,
// the on-screen hero stays as served), the hero section data-island=motion-scroll
// (--li-progress follows scroll). Reduced motion: no transition rule, nothing armed, hero held
// at .5. CLS stays 0. Nocturne only; no network.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Markers' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

const cls = () => {
  globalThis.__shift = 0;
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (!e.hadRecentInput) globalThis.__shift += e.value; })
    .observe({ type: 'layout-shift', buffered: true });
};
const vtRule = () => document.adoptedStyleSheets.some((s) => [...s.cssRules].some((r) => r.cssText.includes('view-transition')));
const items = Array.from({ length: 8 }, (_, i) => ({ label: `Night ${i + 1}`, href: `/n${i + 1}` }));

async function visit(browser, base, reduce) {
  const ctx = await browser.newContext({ reducedMotion: reduce ? 'reduce' : 'no-preference', viewport: { width: 390, height: 700 } });
  const page = await ctx.newPage();
  await page.addInitScript(cls);
  await page.goto(`${base}/markers`);
  for (const s of ['html', 'main', '.li-hero']) await expect(page.locator(s)).toHaveAttribute('data-hydrated', '');
  return { ctx, page };
}

test('motion markers: transition, reveal + stagger rows, hero scroll; reduced = held', async ({ browser }) => {
  const o = await owner(browser, 'motionmarkers', { stepped: true });
  try {
    await shellApi(o.page, 'put', '/admin/api/plugins/content', { enabled: true });
    await publish(o.page, 'markers', [
      { kind: 'hero', title: 'Nocturne opens at dusk', text: 'A quiet place for night owls.' },
      { kind: 'rich_text', spans: [{ text: 'Doors at ten. '.repeat(60) }] },
      { kind: 'links', title: 'Nights', items },
    ]);

    await test.step('served markup carries the markers', async () => {
      const html = await (await o.page.request.get(`${o.base}/markers`)).text();
      expect(html).toMatch(/<html [^>]*data-island="motion-transition"/);
      expect(html).toContain('<main id="main" tabindex="-1" data-island="motion-reveal">');
      expect(html).toContain('<section class="li-hero" data-island="motion-scroll">');
      expect(html.match(/<li data-reveal>/g)).toHaveLength(8);
      expect(html).not.toMatch(/<script>|style="/);
    });

    await test.step('motion on: rule adopted, rows armed then revealed, hero tracks scroll, CLS 0', async () => {
      const { ctx, page } = await visit(browser, o.base, false);
      expect(await page.evaluate(vtRule)).toBe(true);
      const hero = page.locator('.li-hero');
      await expect(hero).not.toHaveClass(/li-rv/);
      const row = page.locator('main li[data-reveal]').last();
      await expect(row).toHaveClass(/li-rv/);
      await expect(row).not.toHaveClass(/li-in/);
      const step = await row.evaluate((e) => getComputedStyle(e).getPropertyValue('--li-i').trim());
      expect(Number(step)).toBeGreaterThanOrEqual(0);
      await row.scrollIntoViewIfNeeded();
      await expect(row).toHaveClass(/li-in/);
      await page.mouse.wheel(0, 120);
      await expect.poll(() => hero.evaluate((e) => e.style.getPropertyValue('--li-progress'))).not.toBe('');
      await page.waitForTimeout(300);
      expect(await page.evaluate(() => globalThis.__shift)).toBeLessThanOrEqual(0.02);
      await ctx.close();
    });

    await test.step('reduced motion: no rule, nothing armed, hero held at .5', async () => {
      const { ctx, page } = await visit(browser, o.base, true);
      expect(await page.evaluate(vtRule)).toBe(false);
      await expect(page.locator('.li-rv:not(.li-in)')).toHaveCount(0);
      expect(await page.locator('.li-hero').evaluate((e) => e.style.getPropertyValue('--li-progress'))).toBe('0.5');
      await ctx.close();
    });
  } finally {
    await o.close();
  }
});
