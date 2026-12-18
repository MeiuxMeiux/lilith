// BETA-UI-02: no horizontal page overflow. Admin shell + every panel route + site pages, at
// 320/390/768/1280/1920 in Vesper, Paper and High Contrast: html and body scrollWidth never
// exceed clientWidth. Shell and site findings fail; a panel route listed in KNOWN (with its
// follow-up card) is reported as open instead, any other panel route fails.
import { test, expect, triage, note } from '../rig/sweep.js';

// Open findings, each a follow-up S card (BETA-UI-02 report); delete a row once it is fixed.
const KNOWN = {};

// Uncaught page errors seen on a route, each carded too.
const ERRORS = {};
const carded = (e) => Object.keys(ERRORS).some((id) => e.includes(` #/p/${id}: `));

/** One finding per overflowing row: its culprits (owner from the element), or the page. */
function overflows(rows) {
  const m = new Map();
  for (const r of rows) {
    if (r.page.html <= 0 && r.page.body <= 0) continue;
    const by = r.page.culprits.length ? r.page.culprits : [{ el: 'html', owner: r.route.startsWith('/') ? 'site' : 'shell' }];
    for (const c of by) {
      const id = `${r.route}|${c.owner}|${c.el}`;
      const e = m.get(id) ?? m.set(id, { ...c, route: r.route, px: 0, skins: new Set(), widths: new Set() }).get(id);
      e.px = Math.max(e.px, r.page.html, r.page.body);
      e.skins.add(r.skin);
      e.widths.add(r.width);
    }
  }
  return [...m.values()].map((e) => ({ ...e, kind: `+${e.px}px`, skins: [...e.skins].join(','), widths: [...e.widths].join(',') }));
}

test('overflow: html/body never wider than the viewport', async ({ sweep }) => {
  const { fail, open } = triage(overflows(sweep.rows), KNOWN);
  note('overflow', open);
  expect(fail, 'horizontal page overflow (shell/site, or an uncarded panel)').toEqual([]);
  note('page error', sweep.errors.filter(carded).map((e) => ({ route: e, el: '', skins: '', widths: '' })));
  expect(sweep.errors.filter((e) => !carded(e)), 'no uncaught page errors during the sweep').toEqual([]);
});
