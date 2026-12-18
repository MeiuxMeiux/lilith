// BETA-E2E-01(b): setup link -> owner passkey -> recovery codes -> styled admin shell ->
// shell Sign out -> sign in, in a real headless Chromium with a CDP WebAuthn virtual authenticator (resident ES256 key,
// user verification on, presence auto-simulated). The authenticator lives only in this
// browser context; no key material leaves it or reaches a file.
import { test, expect } from '@playwright/test';

const base = () => process.env.E2E_BASE;

async function authenticator(page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('WebAuthn.enable', { enableUI: false });
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'internal',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
  const count = async () => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials.length;
  return { count };
}

// The admin shell in app mode: header with the product name and the command button.
async function expectShell(page) {
  const top = page.locator('li-admin-shell header.top');
  await expect(top).toBeVisible();
  await expect(top.locator('.product')).toHaveText('Nocturne');
  await expect(page.getByText('Navigation unavailable')).toHaveCount(0);
}

test('owner passkey: setup, shell, sign out, sign in', async ({ page }) => {
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  const auth = await authenticator(page);
  const link = process.env.E2E_SETUP;
  expect(link, 'globalSetup read the setup link').toMatch(/\/admin\/setup#/);

  await test.step('setup link -> owner passkey', async () => {
    await page.goto(link);
    await expect(page.getByRole('heading', { name: 'Set up the owner account' })).toBeVisible();
    await expect(page, 'token wiped from the address bar').toHaveURL(/\/admin\/setup$/);
    await page.getByLabel('Your name').fill('Nocturne Owner');
    const codes = page.waitForResponse((r) => r.url().endsWith('/admin/api/account/recovery'));
    await page.getByRole('button', { name: 'Create passkey' }).click();
    // BETA-E2E-01b: the setup ceremony counts as a fresh step-up, so codes issue once.
    await expect(page.getByRole('heading', { name: 'Save your recovery codes' })).toBeVisible();
    expect(await auth.count(), 'one resident credential on the authenticator').toBe(1);
    expect((await codes).status(), 'recovery POST allowed right after setup').toBe(200);
    await expect(page.locator('li-admin-setup .codes code'), 'ten recovery codes shown').toHaveCount(10);
    await page.getByRole('checkbox', { name: 'I saved these codes somewhere safe' }).click();
    await page.getByRole('button', { name: 'I saved them' }).click();
    await expect(page.locator('li-admin-setup .codes code'), 'codes gone once saved').toHaveCount(0);
    await expect(page.getByRole('heading', { name: 'Add a second device' })).toBeVisible();
    await page.getByRole('button', { name: 'Later' }).click();
  });

  await test.step('admin shell visible and styled by the skin', async () => {
    await expectShell(page);
    await expect(page).toHaveURL(/\/admin\/$/);
    const look = await page.evaluate(() => ({
      skin: document.documentElement.dataset.skin,
      sheets: [...document.styleSheets].map((s) => s.href ?? ''),
      bg: getComputedStyle(document.body).backgroundColor,
      token: getComputedStyle(document.documentElement).getPropertyValue('--li-bg').trim(),
    }));
    expect(look.skin, 'html wears the default skin').toBe('vesper');
    expect(look.sheets.every((h) => h.startsWith(base() + '/admin/assets/')), 'same-origin sheets only').toBe(true);
    expect(look.token, 'skin colour token applied').not.toBe('');
    expect(look.bg, 'body background comes from the tokens').not.toBe('rgba(0, 0, 0, 0)');
  });

  await test.step('sign out via the shell control (keyboard)', async () => {
    const host = async () => (await page.context().cookies(base())).filter((c) => c.name.startsWith('__Host-'));
    expect(await host(), 'signed in: one __Host- session cookie').toHaveLength(1);
    const out = page.locator('li-admin-shell header.top').getByRole('button', { name: 'Sign out' });
    const done = page.waitForResponse((r) => r.url().endsWith('/admin/api/auth/sign-out'));
    await out.focus();
    await page.keyboard.press('Enter');
    expect((await done).status()).toBe(200);
    await expect(page.getByRole('heading', { name: /^Sign in/ })).toBeVisible();
    expect(await host(), 'session cookie cleared').toHaveLength(0);
    await page.reload();
    await expect(page.getByRole('heading', { name: /^Sign in/ })).toBeVisible();
  });

  await test.step('sign in with the same passkey', async () => {
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await expectShell(page);
    await page.reload();
    await expectShell(page);
  });

  expect(errors, 'no uncaught page errors').toEqual([]);
});
