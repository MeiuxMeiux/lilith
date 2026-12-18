// BETA-E2E-02: a second authenticator joins by the single-use QR link, signs in on its own,
// is removed from the first device, and the last-passkey guard refuses removing the final one.
// Two browser contexts = two devices, each with its own virtual authenticator.
import { test, expect } from '@playwright/test';
import { authenticator, expectShell, owner, panel } from '../rig/owner.js';

test('devices: add by QR link, remove, last passkey kept', async ({ browser }) => {
  const o = await owner(browser, 'devices', { stepped: true }); // the prompt itself: stepup.spec
  const { page, base } = o;
  const rows = () => page.locator('li-account-devices ul[aria-label="Your passkeys"] li.row');
  let link = '';
  try {
    await test.step('link for another device', async () => {
      await panel(page, base, 'account');
      await expect(rows()).toHaveCount(1);
      await page.getByRole('button', { name: 'Link for another device' }).click();
      const shown = page.locator('li-account-add-device');
      await expect(shown.getByRole('img', { name: 'QR code for the add-device link' })).toBeVisible();
      link = (await shown.locator('code[data-secret]').textContent()).trim();
      expect(link).toMatch(new RegExp(`^${base}/admin/add-device#[0-9a-f]{64}$`));
      await shown.getByRole('button', { name: 'Done' }).click();
      await expect(shown.locator('code[data-secret]'), 'link hidden after Done').toHaveCount(0);
    });

    await test.step('second device redeems the link and signs in with its own passkey', async () => {
      const ctx2 = await browser.newContext();
      try {
        const p2 = await ctx2.newPage();
        const a2 = await authenticator(p2);
        await p2.goto(link);
        await expect(p2.getByRole('heading', { name: 'Add this device' })).toBeVisible();
        await expect(p2, 'token wiped from the address bar').toHaveURL(`${base}/admin/add-device`);
        await p2.getByLabel('Name for this passkey').fill('Second phone');
        await p2.getByRole('button', { name: 'Create passkey' }).click();
        await expect(p2.getByRole('heading', { name: 'Passkey added' })).toBeVisible();
        expect(await a2.count(), 'the second authenticator holds its own credential').toBe(1);
        await p2.getByRole('button', { name: 'Sign in with it' }).click();
        await p2.getByRole('button', { name: 'Sign in with a passkey' }).click();
        await expectShell(p2);
        // Single use: the same link again is refused.
        await p2.goto(link);
        await p2.getByLabel('Name for this passkey').fill('Again');
        await p2.getByRole('button', { name: 'Create passkey' }).click();
        await expect(p2.getByRole('alert').filter({ hasText: /used|expired|invalid/i })).toBeVisible();
      } finally {
        await ctx2.close();
      }
    });

    await test.step('remove the second passkey', async () => {
      await page.reload();
      await expect(rows()).toHaveCount(2);
      await page.getByRole('button', { name: 'Remove Second phone' }).click();
      await expect(page.getByRole('status').filter({ hasText: 'Removed "Second phone"' })).toBeVisible();
      await expect(rows()).toHaveCount(1);
    });

    await test.step('last-passkey guard refuses removing the final one', async () => {
      const remove = rows().first().getByRole('button', { name: /^Remove/ });
      const res = page.waitForResponse((r) => r.request().method() === 'DELETE' && r.url().includes('/devices/'));
      await remove.click();
      expect((await res).status(), 'server refuses').toBeGreaterThanOrEqual(400);
      await expect(page.locator('li-account-devices').getByRole('alert')).toBeVisible();
      await page.reload();
      await expect(rows(), 'the final passkey is still there').toHaveCount(1);
      expect(await o.auth.count()).toBe(1);
    });
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});
