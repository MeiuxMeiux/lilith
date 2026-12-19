// BETA-E2E-02a: backup + restore drill from the browser against the real lilithd backups
// plugin. The owner turns Backups on, signs in again (step-up stale), then POSTs to
// /p/backups from the page with the page's own CSRF token: the first write is refused
// with 403 step_up, the shell's li-step-up prompt confirms with the passkey, and the key,
// run and drill go through. The drill prints a NEW file under the data dir; the live
// database stays in place. The age identity is a throwaway generated here per run.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { test, expect } from '@playwright/test';
import { owner, panel, resign, stepUp } from '../rig/owner.js';

// Minimal bech32 (BIP-173) encoder: an age X25519 identity is bech32("age-secret-key-", 32
// random bytes), upper-cased. Test-only, generated fresh, never written anywhere.
const CHARSET = 'qpzry9x8gf2tvdw0s3jn54khce6mua7l';
function polymod(values) {
  const G = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
  let chk = 1;
  for (const v of values) {
    const top = chk >>> 25;
    chk = ((chk & 0x1ffffff) << 5) ^ v;
    for (let i = 0; i < 5; i++) if ((top >>> i) & 1) chk ^= G[i];
  }
  return chk >>> 0;
}
function bech32(hrp, bytes) {
  const data = [];
  let acc = 0;
  let bits = 0;
  for (const b of bytes) {
    acc = (acc << 8) | b;
    bits += 8;
    while (bits >= 5) data.push((acc >>> (bits -= 5)) & 31);
  }
  if (bits) data.push((acc << (5 - bits)) & 31);
  const exp = [...hrp].map((c) => c.charCodeAt(0) >> 5).concat([0], [...hrp].map((c) => c.charCodeAt(0) & 31));
  const mod = polymod([...exp, ...data, 0, 0, 0, 0, 0, 0]) ^ 1;
  const sum = [0, 1, 2, 3, 4, 5].map((i) => (mod >>> (5 * (5 - i))) & 31);
  return `${hrp}1${[...data, ...sum].map((d) => CHARSET[d]).join('')}`;
}
const ageIdentity = () => bech32('age-secret-key-', crypto.randomBytes(32)).toUpperCase();

/** POST from the page with the CSRF token the admin page was served with. */
async function post(page, base, url, body) {
  await page.goto(`${base}/admin/`);
  return page.evaluate(
    async ([u, b]) => {
      const tok = document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') ?? '';
      const headers = { 'content-type': 'application/json', 'x-csrf-token': tok };
      const r = await fetch(u, { method: 'POST', headers, body: JSON.stringify(b ?? {}) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [url, body],
  );
}

test('backups: run a backup, drill a restore into a NEW file, old file kept', async ({ browser }) => {
  const o = await owner(browser, 'backups', { stepped: true }); // enabling a plugin needs step-up
  const { page, base } = o;
  const identity = ageIdentity();
  try {
    await test.step('turn Backups on; the nav lists it', async () => {
      const plugins = await panel(page, base, 'plugins');
      const sw = page.getByRole('switch', { name: 'Enable Backups' });
      const card = plugins.locator('li-plugin-card').filter({ has: sw });
      await sw.click();
      await expect(card.getByText('Backups is on.')).toBeVisible();
      const nav = await page.evaluate(async () => (await fetch('/admin/api/nav')).text());
      expect(nav).toMatch(/"id"\s*:\s*"backups"/);
      await resign(page); // a plain sign-in: step-up is stale again
    });

    await test.step('a write without step-up is refused; the prompt confirms it', async () => {
      const r = await post(page, base, '/p/backups/key', { identity });
      expect(r).toEqual({ status: 403, body: { error: 'step_up' } });
      await page.evaluate(() => {
        window.__stepped = document.querySelector('li-step-up').ask();
      });
      await expect(stepUp(page).getByText('Confirm it\'s you')).toBeVisible();
      await stepUp(page).getByRole('button', { name: 'Confirm with passkey' }).click();
      expect(await page.evaluate(() => window.__stepped)).toBe(true);
    });

    await test.step('save the key, run a backup, run the restore drill', async () => {
      const k = await post(page, base, '/p/backups/key', { identity });
      expect(k.status, JSON.stringify(k.body)).toBe(200);
      expect(k.body.last4).toBe(identity.slice(-4));
      expect(JSON.stringify(k.body)).not.toContain(identity.slice(15));
      const run = await post(page, base, '/p/backups/run');
      expect(run.status, JSON.stringify(run.body)).toBe(200);
      const d = await post(page, base, '/p/backups/drill');
      expect(d.status, JSON.stringify(d.body)).toBe(200);
      expect(d.body.ok, JSON.stringify(d.body)).toBe(true);

      const drills = fs.realpathSync(path.join(o.dir, 'data', 'backups', 'drills'));
      const restored = fs.realpathSync(d.body.path);
      const live = fs.realpathSync(path.join(o.dir, 'data', 'db', 'lilith.sqlite'));
      expect(restored.startsWith(drills + path.sep), restored).toBe(true);
      expect(restored).not.toBe(live);
      expect(fs.readFileSync(restored).subarray(0, 15).toString()).toBe('SQLite format 3');
      expect(fs.existsSync(live), 'live database kept').toBe(true);
    });

    await test.step('status lists the drill with its new path', async () => {
      const s = await page.evaluate(async () => (await fetch('/p/backups/status')).json());
      expect(s.key.last4).toBe(identity.slice(-4));
      expect(s.drills[0].status).toBe('drill_ok');
      expect(s.drills[0].path).toBeTruthy();
    });

    await test.step('HEARTH-08: the panel saves a backup folder; the next run lands in it', async () => {
      const folder = fs.mkdtempSync(path.join(o.dir, 'usb-'));
      await page.goto(`${base}/admin/#/p/backups`);
      await page.reload();
      const bk = page.locator('li-backups');
      await expect(bk.getByRole('button', { name: 'Save folder' })).toBeVisible();
      await bk.getByLabel('Backup folder').fill(folder);
      await bk.getByRole('button', { name: 'Save folder' }).click();
      const into = path.join(folder, 'lilith-backups');
      await expect(bk.getByRole('status')).toHaveText(`Backups now go to ${into}.`);
      await expect(bk.locator('[data-target]')).toHaveText(into);
      await bk.getByRole('button', { name: 'Run backup' }).click();
      await expect.poll(() => fs.existsSync(into) && fs.readdirSync(into, { recursive: true }).length).toBeGreaterThan(0);
    });
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});
