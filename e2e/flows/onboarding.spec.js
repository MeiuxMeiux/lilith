// DS-64 first-run checklist in a real browser (Nocturne only). The product's steps file sits
// beside the data dir; the owner (signed in with a passkey) sees Get started on Home with the
// passkey step ticked and the flavor step open; an unknown id is skipped. Saving a look ticks
// flavor; Open jumps to the step's panel; Hide dismisses it for good (survives a reload).
// At 390 px: no sideways overflow, no native controls. Recipe: `just e2e-onboarding`.
import fs from 'node:fs';
import path from 'node:path';
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const STEPS = `
[[steps]]
id = "passkey"
label = "Sign in with a passkey"
hint = "Add a passkey in Account."
panel = "account"
[[steps]]
id = "warp"
label = "A step lilith has no check for"
[[steps]]
id = "flavor"
label = "Pick a flavor"
hint = "Choose the look of the whole site."
panel = "skins"
`;

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function panel(page, base) {
  await page.goto(`${base}/admin/#/p/onboarding`);
  await page.reload();
  const el = page.locator('li-admin-onboarding');
  await expect(el).toBeAttached();
  return el;
}

test('onboarding: steps from the product file, ticked live, Open, Hide for good', async ({ browser }) => {
  test.setTimeout(120_000);
  const o = await owner(browser, 'onboarding');
  const { page, base, dir, errors } = o;
  try {
    const at = path.join(dir, 'site/settings/onboarding');
    fs.mkdirSync(at, { recursive: true });
    fs.writeFileSync(path.join(at, 'steps.toml'), STEPS);
    await page.setViewportSize({ width: 390, height: 844 });

    let el = await panel(page, base);
    await expect(el.locator('[data-step]')).toHaveCount(2);
    await expect(el.locator('[data-step="passkey"]')).toHaveAttribute('data-done', 'true');
    await expect(el.locator('[data-step="flavor"]')).toHaveAttribute('data-done', 'false');
    await expect(el.locator('[data-count]')).toHaveText('1 of 2 done');

    await el.locator('[data-step="flavor"] li-button[data-act="open"]').click();
    await expect(page).toHaveURL(/#\/p\/skins$/);

    const { settings } = await shellApi(page, 'get', '/admin/api/skin/settings');
    await shellApi(page, 'put', '/admin/api/skin/settings', settings);
    el = await panel(page, base);
    await expect(el.locator('[data-all]')).toBeVisible();
    await expect(el.locator('li-button[data-act="open"]')).toHaveCount(0);

    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(wide).toBeLessThanOrEqual(0);
    const natives = await page.evaluate(() => {
      const deep = (r) => [...r.querySelectorAll('*')].flatMap((e) => [e, ...(e.shadowRoot ? deep(e.shadowRoot) : [])]);
      return deep(document).filter((e) => e.matches('select, input[type="checkbox"], input[type="radio"]')).length;
    });
    expect(natives).toBe(0);

    el = await panel(page, base);
    await el.locator('li-button[data-act="hide"]').click();
    await expect(el.locator('[data-onboarding]')).toHaveCount(0);
    el = await panel(page, base);
    await expect(el).toBeAttached();
    await expect(el.locator('[data-onboarding]')).toHaveCount(0);
    expect((await shellApi(page, 'get', '/admin/api/onboarding')).dismissed).toBe(true);
    expect(errors).toEqual([]);
  } finally {
    await o.close();
  }
});
