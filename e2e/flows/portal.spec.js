// REL-18: the client portal home in a real browser (Nocturne only). The owner switches on
// content + roadmap; /account wears the site chrome and the portal-home island lists what the
// enabled plugins offer (roadmap's "Ideas and votes", perm read live). At 390 and 1440 px: no
// page overflow, no native control, themed scrollbars, no page error. A stranger's /account
// says "Sign in" and the entries API answers 401.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

test('portal home: entries by live perm, site chrome, 390 and 1440', async ({ browser }) => {
  test.setTimeout(120_000);
  const o = await owner(browser, 'portal', { stepped: true });
  const { page, base, errors } = o;
  try {
    for (const id of ['content', 'roadmap']) await shellApi(page, 'put', `/admin/api/plugins/${id}`, { enabled: true });
    const rows = [];
    for (const width of [390, 1440]) {
      await page.setViewportSize({ width, height: 844 });
      await page.goto(`${base}/account`);
      const home = page.locator('[data-island="portal-home"]');
      await expect(home).toHaveAttribute('data-state', 'listed');
      await expect(home.locator('a.li-portal-card', { hasText: 'Ideas and votes' })).toHaveAttribute('href', '/p/roadmap');
      const m = await page.evaluate(measure, { panel: null });
      const themed = await page.evaluate(() => getComputedStyle(document.documentElement).scrollbarColor);
      rows.push({ width, themed, overflow: m.page, colors: m.colors, native: m.native });
    }
    for (const r of rows) {
      expect(r.overflow.html, `overflow at ${r.width}`).toBeLessThanOrEqual(0);
      expect(r.overflow.body, `overflow at ${r.width}`).toBeLessThanOrEqual(0);
      expect(r.native, `native controls at ${r.width}`).toEqual([]);
      expect(r.colors, `default scrollbar colours at ${r.width}`).toEqual([]);
      expect(r.themed, `html scrollbar-color at ${r.width}`).not.toBe('auto');
    }

    const pub = await browser.newContext();
    expect((await pub.request.get(`${base}/admin/api/account/portal`)).status()).toBe(401);
    const stranger = await pub.newPage();
    await stranger.goto(`${base}/account`);
    const out = stranger.locator('[data-island="portal-home"]');
    await expect(out).toHaveAttribute('data-state', 'signed-out');
    await expect(out.getByRole('link', { name: 'Sign in' })).toHaveAttribute('href', '/admin');
    await pub.close();
    expect(errors).toEqual([]);
  } finally {
    await o.close();
  }
});
