// e2e helpers for flows that need a signed-in owner: each spec boots its OWN lilithd in
// <run>/lilithd-<name> (fresh temp data dir, never reused or deleted), creates the owner
// passkey on a CDP virtual authenticator, then signs out and back in so the session is
// NOT stepped up (setup stamps step-up; a plain sign-in does not). Credentials live only
// in the browser context; nothing here reads, exports or writes key material.
import { expect } from '@playwright/test';
import { boot } from './boot.js';

/** A virtual ctap2 platform authenticator on `page` (resident key, UV, auto presence). */
export async function authenticator(page) {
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
  return { cdp, authenticatorId, count };
}

/** The admin shell is up: header with the product name. */
export async function expectShell(page) {
  const top = page.locator('li-admin-shell header.top');
  await expect(top).toBeVisible();
  await expect(top.locator('.product')).toHaveText('Nocturne');
}

/** Setup link -> owner passkey -> skip codes/second device -> shell. */
async function setup(page, link) {
  await page.goto(link);
  await page.getByLabel('Your name').fill('Nocturne Owner');
  await page.getByRole('button', { name: 'Create passkey' }).click();
  await expect(page.getByRole('heading', { name: 'Save your recovery codes' })).toBeVisible();
  await page.getByRole('checkbox', { name: 'I saved these codes somewhere safe' }).click();
  await page.getByRole('button', { name: 'I saved them' }).click();
  await page.getByRole('button', { name: 'Later' }).click();
  await expectShell(page);
}

/** Shell Sign out, then sign in with the passkey: a fresh session with no step-up. */
export async function resign(page) {
  await page.locator('li-admin-shell header.top').getByRole('button', { name: 'Sign out' }).click();
  await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
  await expectShell(page);
}

/**
 * Fresh lilithd `lilithd-<name>` + signed-in owner. Default: re-signed in, NOT stepped up;
 * `{ stepped: true }` keeps the setup session (stepped up for 5 minutes). Resolves
 * { ctx, page, base, dir, auth, errors, close }; `close` closes the context and stops lilithd.
 */
export async function owner(browser, name, { stepped = false, skins = [] } = {}) {
  const srv = await boot(`lilithd-${name}`, { skins });
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  const auth = await authenticator(page);
  await setup(page, srv.setupLink);
  if (!stepped) await resign(page);
  const close = async () => {
    await ctx.close();
    await srv.stop();
  };
  return { ctx, page, base: srv.base, dir: srv.dir, auth, errors, close };
}

/** Open a shell panel by id (`#/p/<id>`) and wait for its element. A hash-only goto is a
 * same-document jump, so reload: the shell re-reads the nav (e.g. after a plugin toggle). */
export async function panel(page, base, id) {
  await page.goto(`${base}/admin/#/p/${id}`);
  await page.reload();
  const el = page.locator(`li-admin-${id}`);
  await expect(el).toBeAttached();
  return el;
}

/** The step-up modal (li-step-up). */
export const stepUp = (page) => page.locator('li-step-up');
