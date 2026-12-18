// BETA-UI-02: one worker-scoped boot + sweep shared by e2e/ui/{overflow,scrollbars,native}.
// A stepped-up owner on its own lilithd (<run>/lilithd-ui<a..z>, one letter per worker so a
// restarted worker never reuses a data dir), every plugin on, two site pages published;
// then for each skin: every nav panel (hash route, same document) and each site page, at
// each width, measured once by rig/measure.js. Specs only filter the shared rows.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect } from '@playwright/test';
import { measure } from './measure.js';
import { owner } from './owner.js';
import { seed, wear } from './seed.js';

export { expect };
export const SKINS = ['vesper', 'paper', 'high-contrast'];
export const SIZES = [[320, 640], [390, 844], [768, 1024], [1280, 800], [1920, 1080]];
export const SITE = ['/', '/about'];

/** Resolves once no request has been in flight for `ms`. */
function quiet(page) {
  let inflight = 0;
  const on = () => inflight++;
  const off = () => (inflight = Math.max(0, inflight - 1));
  page.on('request', on).on('requestfinished', off).on('requestfailed', off);
  return async (ms = 120, max = 8000) => {
    const t0 = Date.now();
    let calm = Date.now();
    while (Date.now() - t0 < max) {
      if (inflight > 0) calm = Date.now();
      else if (Date.now() - calm >= ms) return;
      await page.waitForTimeout(20);
    }
  };
}

const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

const dirty = (m) => m.page.html > 0 || m.page.body > 0 || m.bars.length > 0 || m.colors.length > 0;

async function widths(page, rows, at, panel) {
  for (const [width, height] of SIZES) {
    await page.setViewportSize({ width, height });
    await frames(page);
    await page.waitForTimeout(60); // let media-query re-layouts and short transitions land
    let m = await page.evaluate(measure, { panel });
    if (dirty(m)) { // transients (font swap, nav transitions): a finding must survive a re-measure
      await page.waitForTimeout(300);
      m = await page.evaluate(measure, { panel });
    }
    rows.push({ ...at, width, ...m });
  }
}

async function sweepSkin(page, base, settle, skin, panels, rows, errors) {
  await page.goto(`${base}/admin/`); // the shell's client carries CSRF for the PUT
  await expect(page.locator('li-admin-shell header.top')).toBeVisible();
  await wear(page, skin);
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-skin', skin);
  await expect(page.locator('li-admin-shell header.top')).toBeVisible();
  for (const p of panels) {
    const n = errors.length;
    await page.evaluate((id) => (location.hash = `#/p/${id}`), p.id);
    const el = page.locator(`li-admin-shell ${p.tag}`).first();
    if (!(await el.waitFor({ state: 'attached', timeout: 5000 }).then(() => true, () => false))) {
      errors.push(`${skin} #/p/${p.id}: ${p.tag} never mounted (no chunk defines it?)`);
      continue;
    }
    await settle();
    await widths(page, rows, { skin, route: p.id }, p.tag);
    errors.splice(n, Infinity, ...errors.slice(n).map((e) => `${skin} #/p/${p.id}: ${e}`));
  }
  for (const path of SITE) {
    expect((await page.goto(`${base}${path}`)).status(), `${path} answers`).toBe(200);
    await settle();
    await widths(page, rows, { skin, route: path }, null);
  }
}

export const test = base.extend({
  sweep: [
    async ({ browser }, use, info) => {
      const o = await owner(browser, `ui${String.fromCharCode(97 + (info.workerIndex % 26))}`, { stepped: true });
      const t0 = Date.now();
      try {
        const { page, base: url } = o;
        const settle = quiet(page);
        await seed(page);
        const nav = await (await page.request.get(`${url}/admin/api/nav`)).json();
        const panels = nav.panels.filter((p) => p.enabled !== false && p.tag).map((p) => ({ id: p.id, tag: p.tag }));
        const rows = [];
        for (const skin of SKINS) await sweepSkin(page, url, settle, skin, panels, rows, o.errors);
        fs.writeFileSync(path.join(o.dir, 'sweep.json'), JSON.stringify(rows)); // new file in the run dir
        console.log(`e2e: ui sweep ${rows.length} rows in ${Math.round((Date.now() - t0) / 1000)} s`);
        await use({ rows, panels, errors: o.errors });
      } finally {
        await o.close();
      }
    },
    { scope: 'worker', timeout: 170_000 },
  ],
});

/**
 * Flatten one finding list (`bars` | `colors` | `native`) across rows, merged per
 * (route, owner, element, axis/kind) with the skins and widths it showed at.
 */
export function findings(rows, key) {
  const m = new Map();
  for (const r of rows) {
    for (const f of r[key]) {
      const id = [r.route, f.owner, f.el, f.axis ?? f.kind ?? ''].join('|');
      const e = m.get(id) ?? m.set(id, { ...f, route: r.route, skins: new Set(), widths: new Set() }).get(id);
      e.skins.add(r.skin);
      e.widths.add(r.width);
    }
  }
  return [...m.values()].map((e) => ({ ...e, skins: [...e.skins].join(','), widths: [...e.widths].join(',') }));
}

/** Split findings: `fail` = shell anywhere, or a panel/site route not in `known`; `open` = carded routes. */
export function triage(list, known) {
  const fail = list.filter((f) => f.owner === 'shell' || !Object.hasOwn(known, f.route));
  const open = list.filter((f) => !fail.includes(f));
  return { fail, open };
}

/** Attach open (known, carded) findings to the test report and the console. */
export function note(title, open) {
  for (const f of open) {
    const line = `${f.route}: ${f.el} ${f.axis ?? f.kind ?? ''} [${f.skins} @ ${f.widths}]`;
    test.info().annotations.push({ type: `open: ${title}`, description: line });
    console.log(`  open ${title}: ${line}`);
  }
}
