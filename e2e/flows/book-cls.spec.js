// DS-84: the booking form does not move once it hydrates. The choice chips are served in the
// markup (a radiogroup of plain buttons, labelled by the island); `@media (scripting: enabled)` shows them and hides the
// typed input from the first paint, so the island only binds them: CLS <= .02 at 390 and 1440,
// the block below the form never moves. With JS off the typed input shows and the chips do not.
// Nocturne only; no network.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Book' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

const cls = () => {
  globalThis.__shift = 0;
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (!e.hadRecentInput) globalThis.__shift += e.value; })
    .observe({ type: 'layout-shift', buffered: true });
};
const items = [{ label: 'Write to us', href: '/contact', note: 'Clubs, parties, private events' }];

test('booking form: served chips, no shift on hydrate (390 + 1440), no-JS keeps the input', async ({ browser }) => {
  const o = await owner(browser, 'bookcls', { stepped: true });
  try {
    await shellApi(o.page, 'put', '/admin/api/plugins/content', { enabled: true });
    await shellApi(o.page, 'put', '/admin/api/plugins/intake', { enabled: true });
    await shellApi(o.page, 'put', '/admin/api/plugins/intake/settings', { settings: { tz: 'UTC', requests: { enabled: true, per_day: 1 } } });
    await publish(o.page, 'book', [{ kind: 'booking_form', title: 'Book a date' }, { kind: 'links', title: 'Booking', items }]);

    const html = await (await o.page.request.get(`${o.base}/book`)).text();
    expect(html).toMatch(/<input [^>]*id="book-kind"[^>]*data-choices=[^>]*><div class="li-book-chips" role="radiogroup"><button type="button" class="li-book-chip" role="radio" aria-checked="false"/);
    expect(html).not.toMatch(/<script>|style="/);

    for (const width of [390, 1440]) {
      await test.step(`${width}: chips from first paint, CLS <= .02`, async () => {
        const ctx = await browser.newContext({ viewport: { width, height: 800 } });
        const page = await ctx.newPage();
        await page.addInitScript(cls);
        await page.goto(`${o.base}/book`);
        await expect(page.locator('form.li-book')).toHaveClass(/li-book-on/);
        await expect(page.locator('#book-kind')).toHaveAttribute('type', 'hidden');
        await expect(page.locator('[data-field=kind] .li-book-chips')).toHaveCount(1);
        await page.locator('.li-book-chip').first().click();
        await expect(page.locator('.li-book-chip').first()).toHaveAttribute('aria-checked', 'true');
        expect(await page.locator('#book-kind').inputValue()).not.toBe('');
        await page.waitForTimeout(300);
        expect(await page.evaluate(() => globalThis.__shift)).toBeLessThanOrEqual(0.02);
        await ctx.close();
      });
    }

    await test.step('no JS: typed input shows, chips do not', async () => {
      const ctx = await browser.newContext({ viewport: { width: 390, height: 800 }, javaScriptEnabled: false });
      const page = await ctx.newPage();
      await page.goto(`${o.base}/book`);
      await expect(page.locator('#book-kind')).toBeVisible();
      await expect(page.locator('.li-book-chips:visible')).toHaveCount(0);
      await ctx.close();
    });
  } finally {
    await o.close();
  }
});
