// REL-20: the downloads page in a real browser (Nocturne only). A throwaway Ed25519 key made
// in memory signs two releases; the owner switches the rollout on and publishes both. At 390
// and 1440 px: each file shows its signature link, the Windows note and how to verify; the
// previous version is kept for rollback; no page overflow, no native control, themed
// scrollbars, no page error.
import { test, expect } from '@playwright/test';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
const pub = publicKey.export({ format: 'der', type: 'spki' }).subarray(-32).toString('base64');

function signed(version) {
  const now = Math.floor(Date.now() / 1000) - 60;
  const host = 'https://dl.nocturne.example/releases/nocturne-desktop';
  const asset = (os, file) => ({ os, arch: 'x86_64', url: `${host}/${version}/${file}`, sha256: 'ab'.repeat(32), size: 48_234_496 });
  const manifest = JSON.stringify({
    channel: 'stable', version, released: now, expires: now + 86_400, notes: 'Nocturne desktop',
    assets: [asset('linux', `Nocturne_${version}_amd64.AppImage`), asset('windows', `Nocturne_${version}_x64-setup.exe`)],
  });
  const sig = crypto.sign(null, Buffer.from(`lilith-manifest-v1\n${manifest}`), privateKey).toString('base64');
  return { manifest, sig };
}

test('downloads page: sig links, verify, previous version, 390 and 1440', async ({ browser }) => {
  test.setTimeout(120_000);
  const o = await owner(browser, 'downloads', { stepped: true });
  const { page, base, errors } = o;
  try {
    const keys = path.join(o.dir, 'data', 'downloads');
    fs.mkdirSync(keys, { recursive: true });
    fs.writeFileSync(path.join(keys, 'release-keys.pub'), `${pub}\n`);
    await shellApi(page, 'put', '/admin/api/downloads', { rollout: true });
    for (const v of ['v0.1.0', 'v0.2.0']) await shellApi(page, 'post', '/admin/api/downloads/releases/stable', signed(v));
    const rows = [];
    for (const width of [390, 1440]) {
      await page.setViewportSize({ width, height: 844 });
      await page.goto(`${base}/downloads`);
      await expect(page.locator('.hd-version')).toHaveText('v0.2.0 on stable');
      await expect(page.locator('.hd-sig').first()).toHaveAttribute('href', /v0\.2\.0\/Nocturne_v0\.2\.0_amd64\.AppImage\.sig$/);
      await expect(page.locator('.hd-os')).toHaveCount(2);
      await expect(page.locator('.hd-prev')).toContainText('v0.1.0, kept for rollback');
      await expect(page.getByRole('link', { name: 'release public key' })).toHaveAttribute('href', '/downloads/release-keys.pub');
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
    expect((await page.request.get(`${base}/downloads/release-keys.pub`)).status()).toBe(200);
    expect(errors).toEqual([]);
  } finally {
    await o.close();
  }
});
