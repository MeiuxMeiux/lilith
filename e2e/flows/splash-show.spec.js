// REL2-B: the public splash shows real pictures and an easy skin try-on. With the same-origin
// manifests the splash server serves (/shots/faces.json, /box/box.json, /art/hero.json; here
// routed from the committed instance/splash files), a signed-out visitor sees every faces tile, box face and hero plane load an
// image (naturalWidth > 0), every faces tile shows content (luminance spread above a floor), the flavor gallery in showcase mode (chips, no textarea, no select,
// no review dock), and a chip swaps <html data-skin> and the faces-fan captures (data-shots).
import fs from 'node:fs';
import path from 'node:path';
import { test, expect } from '@playwright/test';
import { REPO } from '../rig/boot.js';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Splash' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

// The committed splash pictures and manifests (instance/splash/{shots,box,art}), served as the
// splash server would: the guards below look at the real captures, not stand-ins.
const SITE = path.join(REPO, 'instance', 'splash');
const TYPES = { webp: 'image/webp', json: 'application/json' };
// A tile whose visible picture is near one flat colour (a black capture) reads as an empty box.
const FLOOR = 6;
const FLAVORS = [
  { id: 'nocturne', name: 'Nocturne', idea: 'Deep night, one warm accent' },
  { id: 'paper', name: 'Paper', idea: 'Ink on cream' },
  { id: 'velvet', name: 'Velvet', idea: 'Soft and rich' },
];
const BLOCKS = [
  { kind: 'plugin', name: 'depth-hero', text: 'Nocturne opens at dusk.' },
  { kind: 'plugin', name: 'faces-fan', text: 'Five faces from one repo.' },
  { kind: 'plugin', name: 'product-box', text: 'Linux installers today.' },
  { kind: 'flavor_gallery', title: 'Skins', picks: [], flavors: FLAVORS },
];

async function route(page) {
  await page.route(/\/(shots|box|art)\//, (r) => {
    const [, dir, name] = new URL(r.request().url()).pathname.split('/');
    const f = path.join(SITE, dir, name);
    const type = TYPES[name.split('.').pop()];
    return type && /^[a-z0-9][a-z0-9.-]*$/.test(name) && fs.existsSync(f)
      ? r.fulfill({ contentType: type, body: fs.readFileSync(f) }) : r.fulfill({ status: 404 });
  });
}

/** Luminance standard deviation (0-255) of what the visitor sees in each faces tile. */
async function spread(page) {
  const out = [];
  for (const tile of await page.locator('.ff-shot').all()) {
    const png = (await tile.screenshot()).toString('base64');
    out.push(await page.evaluate(async (b64) => {
      const bytes = Uint8Array.from(atob(b64), (ch) => ch.charCodeAt(0));
      const bmp = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const c = new OffscreenCanvas(bmp.width, bmp.height).getContext('2d');
      c.drawImage(bmp, 0, 0);
      // Inset 5% a side: the border and the page behind the rounded corners are not the picture.
      const [x, y] = [Math.round(bmp.width * 0.05), Math.round(bmp.height * 0.05)];
      const d = c.getImageData(x, y, bmp.width - 2 * x, bmp.height - 2 * y).data;
      let n = 0, sum = 0, sq = 0;
      for (let i = 0; i < d.length; i += 4) { const y = 0.2126 * d[i] + 0.7152 * d[i + 1] + 0.0722 * d[i + 2]; n++; sum += y; sq += y * y; }
      return Math.sqrt(Math.max(0, sq / n - (sum / n) ** 2));
    }, png));
  }
  return out;
}

const loaded = (page, sel) => page.locator(sel).evaluateAll((imgs) => imgs.map((i) => (i.complete ? i.naturalWidth : -1)));

test('splash showcase: real pictures in every tile, chip try-on, no native controls', async ({ browser }) => {
  const o = await owner(browser, 'splashshow', { stepped: true });
  try {
    await shellApi(o.page, 'put', '/admin/api/plugins/content', { enabled: true });
    await publish(o.page, 'splash', BLOCKS);
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    const page = await ctx.newPage();
    await route(page);
    await page.goto(`${o.base}/splash?skin=nocturne`);
    for (const name of ['depth-hero', 'faces-fan', 'product-box']) {
      const el = page.locator(`[data-island="${name}"]`);
      await el.scrollIntoViewIfNeeded();
      await expect(el, name).toHaveAttribute('data-hydrated', '');
    }
    const fan = page.locator('[data-island=faces-fan]');
    await expect(fan).toHaveAttribute('data-shots', 'nocturne');
    await expect(page.locator('.ff-shot img')).toHaveCount(5);
    await expect(page.locator('.pb-face img')).toHaveCount(6);
    await expect(page.locator('.dh-plane img')).not.toHaveCount(0);
    await expect.poll(async () => (await loaded(page, '.ff-shot img, .pb-face img, .dh-plane img')).every((w) => w > 0),
      'every picture decoded').toBe(true);
    expect((await loaded(page, '.ff-shot img, .pb-face img, .dh-plane img')).filter((w) => w <= 0), 'blank tiles').toEqual([]);
    const sd = await spread(page);
    console.log(`faces tile luminance spread: ${sd.map((v) => v.toFixed(1)).join(' ')}`);
    await page.locator('[data-island=faces-fan]').screenshot({ path: path.join(process.env.E2E_DIR, 'splash-faces-1280.png') });
    expect(sd.filter((v) => v < FLOOR), `black-box tiles (spread ${sd.map((v) => v.toFixed(1))})`).toEqual([]);

    const show = page.locator('.li-flavors .li-flavor-show');
    await expect(show, 'signed out: showcase').toBeVisible();
    await expect(page.locator('textarea, select, input[type=checkbox], input[type=radio]'), 'no native controls').toHaveCount(0);
    await expect(page.locator('.li-flavor-dock'), 'no review dock signed out').toHaveCount(0);
    expect((await page.evaluate(measure, { panel: null })).native, 'measure: native').toEqual([]);
    const chips = page.locator('.li-flavor-chip');
    await expect(chips).toHaveCount(FLAVORS.length);
    await expect(chips.first()).toHaveAttribute('aria-pressed', 'true');
    await page.locator('.li-flavor-chip[data-skin=paper]').click();
    await expect(page.locator('html')).toHaveAttribute('data-skin', 'paper');
    await expect(page.locator('.li-flavor-chip[data-skin=paper]')).toHaveAttribute('aria-pressed', 'true');
    await expect(fan, 'fan follows the skin').toHaveAttribute('data-shots', 'paper');
    await expect(page.locator('.ff-shot img').first()).toHaveAttribute('src', /\/shots\/paper-/);
    expect(new URL(page.url()).searchParams.get('skin'), 'shareable link').toBe('paper');
    await ctx.close();
  } finally {
    await o.close?.();
  }
});
