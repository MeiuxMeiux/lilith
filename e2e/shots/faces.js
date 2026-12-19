// REL2-B L-04: the splash faces-fan captures, per splash skin. A scratch lilithd (beta seed:
// every plugin on, Nocturne home + about) is shot at 1280x800: Site (/, plus a 390 phone crop),
// Portal (/account, signed in; `just shots-faces` builds lilithd with releases, runs and household
// so the portal shows Your seats, Your family, Downloads and Ideas and votes, not one card),
// Admin (/admin shell); a second scratch lilithd with --hearth
// gives Installer (the wizard, /admin/hearth); Desktop is the client renderer (file://, shared
// by every skin). PNGs land in SHOTS_OUT (just shots faces turns them into webp) with
// faces.json: {skins:{<skin>:{<Label>:"/shots/<skin>-<label>.webp"}}}. Fictional copy only.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { test } from '@playwright/test';
import { REPO, boot } from '../rig/boot.js';
import { owner } from '../rig/owner.js';
import { seed } from '../rig/seed.js';

// The splash flavor gallery's skins (instance/splash/pages/home.toml), in its order.
const SKINS = ['vesper', 'velvet', 'obsidian-gold', 'ivory-serif', 'nocturne', 'paper', 'high-contrast'];
const SIZE = { width: 1280, height: 800 };
// Each skin in its own default variant (headless Chromium would otherwise ask for light).
const variant = (id) => fs.readFileSync(path.join(REPO, 'skins', id, 'skin.toml'), 'utf8').match(/default_variant = "(\w+)"/)?.[1] ?? 'dark';
const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);
// The wizard shows this machine's data dir and port: swap them for neutral example values.
async function neutral(page, dir) {
  await page.locator('li-admin-hearth [data-check="clock"]').waitFor();
  const left = await page.evaluate((d) => {
    const walk = (root) => {
      const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
      for (let n = root; n; n = w.nextNode()) {
        if (n.nodeType === 3) n.data = n.data.split(d).join('~/.local/share/lilith').replace(/port \d+/g, 'port 8080');
        else if (n.shadowRoot) walk(n.shadowRoot);
      }
    };
    walk(document.body);
    return document.body.innerText.includes(d);
  }, dir);
  if (left) throw new Error('faces: the installer still shows the scratch dir');
}
// The desktop renderer outside Tauri: a stand-in bridge with a healthy Core, updates off.
const TAURI = (version) => {
  const replies = { core_info: { url: 'http://core.localhost' }, update_status: { configured: false, currentVersion: version } };
  window.__TAURI__ = { core: { invoke: async (c) => replies[c] ?? null } };
};
const OUT = process.env.SHOTS_OUT;

async function shot(page, url, file, { size = SIZE, before } = {}) {
  await page.setViewportSize(size);
  await page.goto(url);
  await page.waitForLoadState('networkidle');
  await page.evaluate(() => document.fonts?.ready);
  await before?.();
  await page.screenshot({ path: path.join(OUT, `${file}.png`) });
}

test('faces: Site, Portal, Admin, Desktop, Installer per splash skin', async ({ browser }) => {
  if (!OUT || !path.isAbsolute(OUT)) throw new Error('faces: SHOTS_OUT must be an absolute dir');
  fs.mkdirSync(OUT, { recursive: true });
  const faces = {};
  const add = (skin, label) => ((faces[skin] ??= {})[label] = `/shots/${skin}-${label.toLowerCase()}.webp`);

  const o = await owner(browser, 'faces', { stepped: true });
  try {
    await seed(o.page);
    for (const skin of SKINS) {
      const mode = variant(skin);
      await o.page.emulateMedia({ colorScheme: mode });
      await shellApi(o.page, 'put', '/skin/choice', { skin, mode });
      const q = `?skin=${skin}&mode=${mode}`;
      await shot(o.page, `${o.base}/${q}`, `${skin}-site`);
      await shot(o.page, `${o.base}/${q}`, `${skin}-site-390`, { size: { width: 390, height: 844 } });
      await shot(o.page, `${o.base}/account${q}`, `${skin}-portal`, { size: { width: 960, height: 600 } }); // 16:10, cards fill it
      await shot(o.page, `${o.base}/admin`, `${skin}-admin`);
      for (const l of ['Site', 'Portal', 'Admin']) add(skin, l);
    }
  } finally {
    await o.close();
  }

  const h = await boot('lilithd-facesinstall', { hearth: true });
  const ctx = await browser.newContext();
  try {
    const page = await ctx.newPage();
    for (const skin of SKINS) {
      const mode = variant(skin);
      await page.emulateMedia({ colorScheme: mode });
      const url = `${h.base}/admin/hearth?skin=${skin}&mode=${mode}#${h.hearthToken}`;
      await shot(page, url, `${skin}-installer`, { before: () => neutral(page, h.dir) });
      add(skin, 'Installer');
    }
    const conf = JSON.parse(fs.readFileSync(path.join(REPO, 'apps/client/src-tauri/tauri.conf.json'), 'utf8'));
    await page.addInitScript(TAURI, conf.version);
    await page.route('http://core.localhost/**', (r) => r.fulfill({ body: 'ok' }));
    await page.emulateMedia({ colorScheme: 'dark' });
    const desk = pathToFileURL(path.join(REPO, 'apps/client/renderer/index.html')).href;
    await shot(page, desk, 'desktop');
    for (const skin of SKINS) faces[skin].Desktop = '/shots/desktop.webp';
  } finally {
    await ctx.close();
    await h.stop();
  }
  fs.writeFileSync(path.join(OUT, 'faces.json'), `${JSON.stringify({ skins: faces }, null, 1)}\n`);
});
