// HEARTH-03c: the Hearth first-run wizard in a real browser on a 390 px phone viewport.
// lilithd boots with --hearth (the tray's flag); the page opens /admin/hearth#<wizard token>
// like the tray will, walks Website + Only this computer to Done with a CDP virtual
// authenticator, and every step fits (no page overflow, no native controls). After the
// owner exists the wizard gate answers 404 even with the token. Fixture: "Nocturne".
import { test, expect } from '@playwright/test';
import { boot } from '../rig/boot.js';
import { authenticator, expectShell } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

test('hearth: wizard walks Website + Only this computer to Done', async ({ browser }) => {
  const h = await boot('lilithd-hearth', { hearth: true });
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 } });
  try {
    const page = await ctx.newPage();
    await authenticator(page);
    const fits = async (step) => {
      const m = await page.evaluate(measure, { panel: 'li-admin-hearth' });
      expect(Math.max(m.page.html, m.page.body), `overflow at ${step}: ${JSON.stringify(m.page.culprits)}`).toBeLessThanOrEqual(0);
      expect(m.native, `native controls at ${step}`).toEqual([]);
    };
    const heading = (name) => expect(page.getByRole('heading', { name })).toBeVisible();
    const next = (name = 'Next') => page.getByRole('button', { name, exact: true }).click();

    await page.goto(`${h.base}/admin/hearth#${h.hearthToken}`);
    await heading('Checking this computer');
    expect(page.url(), 'token wiped from the address bar').not.toContain(h.hearthToken);
    await expect(page.locator('li-admin-hearth [data-check="clock"]')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Next', exact: true })).toBeEnabled();
    await fits('checks');
    await next();

    await heading('What are you launching?');
    await expect(page.getByRole('radio', { name: /^Website:/ })).toHaveAttribute('aria-checked', 'true');
    await fits('what');
    await next();

    await heading('Where will people reach it?');
    await expect(page.getByRole('radio', { name: /^Only this computer:/ })).toHaveAttribute('aria-checked', 'true');
    await expect(page.getByRole('radio', { name: /^Share a preview link:/ })).toHaveAttribute('aria-disabled', 'true');
    await fits('where');
    await next();

    await heading('Make your owner key');
    await page.getByLabel('Your name').fill('Nocturne Owner');
    await page.getByRole('button', { name: 'Create passkey' }).click();
    await heading('Save your recovery codes');
    await fits('codes');
    await expect(page.getByRole('button', { name: 'Next', exact: true })).toBeDisabled();
    await page.getByRole('switch', { name: 'I saved these codes somewhere safe' }).click();
    await next();

    for (const [title, button] of [['Turn things on', 'Next'], ['Your keys (optional)', 'Next (skip is fine)'], ['Backups', 'Next']]) {
      await heading(title);
      await expect(page.locator('li-admin-hearth .embed > *')).toBeAttached();
      await fits(title);
      await next(button);
    }

    await heading('Your site is live');
    await fits('done');
    const closed = await page.evaluate(async (t) => (await fetch('/hearth/api/state', { headers: { 'x-hearth-token': t } })).status, h.hearthToken);
    expect(closed, 'the gate closes once the owner exists').toBe(404);
    await page.getByRole('button', { name: 'Open my admin' }).click();
    await expectShell(page);
  } finally {
    await ctx.close();
    await h.stop();
  }
});
