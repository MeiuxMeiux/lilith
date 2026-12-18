// UI review 2026-12-15 #1: the signed-out admin card (sign-in, setup and redeem share
// auth.css) fits a 390 px phone: no sideways page scroll, the card's border box inside
// the viewport. A fresh context, so no session: /admin shows the auth card.
import { test, expect } from '@playwright/test';

const base = () => process.env.E2E_BASE;

for (const width of [320, 390]) {
  test(`signed-out admin card fits ${width} px`, async ({ browser }) => {
    const ctx = await browser.newContext({ viewport: { width, height: 844 } });
    const page = await ctx.newPage();
    await page.goto(`${base()}/admin/`);
    const card = page.locator('li-admin-sign-in, li-admin-setup, li-admin-redeem').locator('.card').first();
    await expect(card).toBeVisible();
    const m = await page.evaluate(() => {
      const d = document.documentElement;
      return { scroll: Math.max(d.scrollWidth, document.body.scrollWidth), client: d.clientWidth };
    });
    expect(m.scroll, 'no horizontal page scroll').toBeLessThanOrEqual(m.client);
    const box = await card.boundingBox();
    expect(box.x, 'card left edge on screen').toBeGreaterThanOrEqual(0);
    expect(box.x + box.width, 'card right edge on screen').toBeLessThanOrEqual(width);
    await ctx.close();
  });
}
