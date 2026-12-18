// F8-08 funnels in a real browser (Nocturne only), at 390 and 1440 px. The owner makes a
// funnel from the waitlist starter and puts it live in the Funnels panel in under 10
// clicks (li-* only, no overflow); a signed-out visitor walks landing -> sign-up ->
// thank-you with no script, and the lead shows up masked in the panel.
// Needs lilithd built with `--features funnels` (`just e2e-funnels`); skipped otherwise.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);
const overflow = (page) => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
const native = (el) => el.evaluate((n) => [n, n.shadowRoot.querySelector('li-funnel-view')].filter(Boolean)
  .map((h) => h.shadowRoot.querySelectorAll('select, button, input, textarea, [style]').length).reduce((a, b) => a + b, 0));

for (const [width, tag] of [[390, 'narrow'], [1440, 'wide']]) {
  test(`funnels at ${width} px: starter -> live -> a sign-up -> the lead`, async ({ browser }) => {
    test.setTimeout(120_000);
    const o = await owner(browser, `funnels${tag}`, { stepped: true });
    const { page, base, errors } = o;
    try {
      await page.setViewportSize({ width, height: 900 });
      const { plugins } = await shellApi(page, 'get', '/admin/api/plugins');
      test.skip(!plugins.some((p) => p.id === 'funnels'), 'lilithd built without --features funnels');
      await shellApi(page, 'put', '/admin/api/plugins/funnels', { enabled: true });
      await page.goto(`${base}/admin/#/p/funnels`);
      await page.reload();
      const panel = page.locator('li-admin-funnels');
      await expect(panel.locator('[data-empty]')).toBeVisible();

      let clicks = 0;
      const click = async (loc) => (clicks++, await loc.click());
      await click(panel.locator('li-button[data-act="new"]'));
      await panel.locator('li-input[data-field="title"] input').fill(`Nocturne list ${width}`);
      await click(panel.locator('li-button[data-act="create"]'));
      const view = panel.locator('li-funnel-view');
      await expect(view.locator('[data-step]')).toHaveCount(3);
      expect(await overflow(page)).toBeLessThanOrEqual(0);
      await click(view.locator('li-button[data-act="live"]'));
      await click(view.locator('li-button[data-act="confirm"]'));
      await expect(view.locator('[role="status"]')).toContainText('is live');
      expect(clicks).toBeLessThan(10);
      expect(await native(panel)).toBe(0);
      expect(await overflow(page)).toBeLessThanOrEqual(0);

      const slug = `nocturne-list-${width}`;
      const visitor = await browser.newContext({ baseURL: base, javaScriptEnabled: false, viewport: { width, height: 900 } });
      const v = await visitor.newPage();
      await v.goto(`/p/funnels/${slug}`);
      await expect(v.locator('h1, h2').first()).toContainText('Nocturne is almost ready');
      await v.locator('a.li-button').click();
      await v.locator('input[name="email"]').fill(`fan${width}@example.test`);
      await v.waitForTimeout(1800); // the bot check's minimum fill time
      await v.locator('button[type="submit"]').click();
      await expect(v.locator('body')).toContainText('You are on the list');
      expect(await v.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
      await visitor.close();

      await view.locator('li-button[data-act="back"]').click();
      await panel.locator(`[data-funnel="${slug}"] li-button[data-act="open"]`).click();
      await expect(view.locator('[data-lead]')).toHaveCount(1);
      await expect(view.locator('[data-lead] code')).toContainText('@example.test');
      expect(errors).toEqual([]);
    } finally {
      await o.close();
    }
  });
}
