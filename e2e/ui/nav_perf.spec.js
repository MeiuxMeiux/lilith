// NAV-PERF (CARDS H14-01 / H14-03 accept lines, measured in real headless Chromium): a
// 200-entry nav (groups, sub-groups, pins, "More" filter; every perm granted) served
// through page.route over the rig's real lilithd + signed-in owner. Each sample starts at
// the real input event's timeStamp and ends when the UI shows the result, style + layout
// forced, plus the next frame's main-thread paint ("busy"; vsync idle is not counted: the
// probe settles inside the event dispatch, never on a timer Chromium defers past a frame,
// "frame" = to after paint, printed only). p95 over 20 runs after 4 warm-ups:
// rail expand/collapse, group toggle, filter keystroke < 16 ms; palette open < 50 ms.
// Budgets are the card's and are never loosened here. Loopback only, no third party.
// A loaded host (1-min loadavg > cores/2, before or after) prints `SKIP nav_perf: host load
// <n>` with the numbers and skips the budget asserts; a quiet host asserts them.
import { cpus, loadavg } from 'node:os';
import { test, expect, chromium } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { QUERIES, STORE, WARMQ, arm, traced, moreLabels, moving, p95, round, stressDoc, stressPanels, take } from '../rig/navstress.js';

const RUNS = 20;
const WARM = 4; // even: every toggle series ends where it began
const NAV = 'li-admin-shell li-admin-nav';
const BUSY = cpus().length / 2;

// SKIP (not a fail) when Playwright's headless Chromium is not installed.
const CHROMIUM = await chromium.launch().then((b) => b.close().then(() => true), () => false);
test.skip(!CHROMIUM, 'SKIP: Playwright Chromium not installed');

/** One timed interaction: arm in page, act with real input, read the probe. */
async function once(page, probe, act) {
  await page.evaluate(arm, probe);
  await act();
  return page.evaluate(take);
}

/** NAV_PERF_PROFILE=1: CPU profile of one `act`, top self-time functions to the console. */
async function hot(page, label, act) {
  if (!process.env.NAV_PERF_PROFILE) return;
  await traced(page.context().browser(), page, label, act);
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Profiler.enable');
  await cdp.send('Profiler.setSamplingInterval', { interval: 100 });
  await cdp.send('Profiler.start');
  for (let i = 0; i < 6; i++) await act();
  const { profile } = await cdp.send('Profiler.stop');
  const self = new Map();
  const dt = profile.timeDeltas ?? [];
  const byId = new Map(profile.nodes.map((n) => [n.id, n]));
  profile.samples.forEach((id, i) => {
    const f = byId.get(id).callFrame;
    const k = `${f.functionName || '(anon)'} ${f.url.split('/').pop()}:${f.lineNumber + 1}`;
    self.set(k, (self.get(k) ?? 0) + (dt[i] ?? 0) / 1000);
  });
  const top = [...self].filter(([k]) => !k.startsWith('(idle)')).sort((a, b) => b[1] - a[1]).slice(0, 8);
  console.log(`nav-perf hot (${label}, 6 runs): ${top.map(([k, ms]) => `${k} ${round(ms)}ms`).join(' | ')}`);
}

async function series(page, label, step) {
  const rows = [];
  for (let i = 0; i < WARM + RUNS; i++) {
    const r = await step(i);
    if (i >= WARM) rows.push(r);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  }
  const busy = rows.map((r) => r.busy);
  const q = (k) => round(p95(rows.map((r) => r[k])));
  const late = rows.filter((r) => r.late).length; // settled only via timer polling (see arm)
  const out = { label, p95: round(p95(busy)), max: round(Math.max(...busy)), work: q('work'), frameP95: q('frame'), late };
  console.log(`nav-perf: ${label} p95 ${out.p95} ms (max ${out.max}; script+layout p95 ${out.work}, to-paint p95 ${out.frameP95}; late ${late}) over ${RUNS}`);
  return out;
}

test('nav-perf: 200-entry rail + palette budgets in real Chromium', async ({ browser }) => {
  test.setTimeout(120_000);
  const load0 = loadavg()[0];
  const o = await owner(browser, 'navperf');
  try {
    const { page, base } = o;
    await page.route(`${base}/admin/api/nav`, async (route) => {
      const res = await route.fetch();
      await route.fulfill({ response: res, json: stressDoc(await res.json()) });
    });
    const ids = stressPanels('li-x').map((p) => p.id);
    const pins = [ids[5], ids[40], ids[90], ids[150], ids[199]];
    await page.evaluate(([k, v]) => localStorage.setItem(k, v), [STORE, JSON.stringify({ collapsed: false, closed: [], density: 'compact', pins, recents: [] })]);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(`${base}/admin/`);
    const nav = page.locator(NAV);
    await expect(nav.locator('a[data-id]')).toHaveCount(200 + pins.length);
    await expect(nav.locator('h2.pinned')).toBeVisible();

    const results = [];
    const tool = nav.locator('.foot button.tool');
    results.push(await series(page, 'rail collapse/expand', (i) =>
      once(page, { event: 'click', until: 'rail', arg: i % 2 === 0 }, () => tool.click())));
    await expect(nav.locator('ul.rail')).toHaveCount(0); // even count: back to expanded
    await hot(page, 'rail', () => tool.click());

    const head = nav.locator('button.head[data-key="Content"]');
    results.push(await series(page, 'group toggle (Content, 56 entries)', (i) =>
      once(page, { event: 'click', until: 'group', arg: { key: 'Content', open: i % 2 === 1 } }, () => head.click())));
    await expect(head).toHaveAttribute('aria-expanded', 'true');
    await hot(page, 'group', () => head.click());

    const filter = nav.locator('input.filter[aria-label="Filter more in Growth"]');
    await filter.focus();
    const labels = moreLabels();
    let prev = '';
    results.push(await series(page, 'filter keystroke (Growth More, 32)', (i) => {
      const q = [...WARMQ, ...QUERIES][i];
      const n = labels.filter((l) => l.toLowerCase().includes(q)).length;
      const key = q.length > prev.length ? q.at(-1) : 'Backspace';
      if (Math.abs(q.length - prev.length) !== 1) throw new Error(`query step ${prev} -> ${q}`);
      prev = q;
      return once(page, { event: 'keydown', settle: 'input', until: 'filter', arg: { id: 'g-growth-more', n } }, () => page.keyboard.press(key));
    }));
    await hot(page, 'filter (c, Backspace)', async () => (await page.keyboard.press('c'), await page.keyboard.press('Backspace')));

    await nav.locator('a[data-id]').first().focus(); // focus inside the shell, as a user would
    results.push(await series(page, 'palette open (Ctrl+K -> visible + focused)', async () => {
      const r = await once(page, { event: 'keydown', until: 'palette' }, () => page.keyboard.press('Control+k'));
      await once(page, { event: 'keydown', until: 'shut' }, () => page.keyboard.press('Escape'));
      return r;
    }));
    await hot(page, 'palette (open, Esc)', async () => (await page.keyboard.press('Control+k'), await page.keyboard.press('Escape')));

    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.keyboard.press('Control+k');
    await expect(page.locator('li-admin-shell li-command-palette input.field')).toBeFocused();
    const still = await page.evaluate(moving);
    await page.keyboard.press('Escape');

    test.info().annotations.push(...results.map((r) => ({ type: 'nav-perf', description: `${r.label}: p95 ${r.p95} ms` })));
    expect(still, 'reduced motion: no transition/animation duration > 0').toEqual([]);
    expect(o.errors, 'page errors').toEqual([]);
    const load = round(Math.max(load0, loadavg()[0]));
    if (load > BUSY) {
      const msg = `SKIP nav_perf: host load ${load} (> ${BUSY}): ${results.map((r) => `${r.label} p95 ${r.p95} ms`).join('; ')}`;
      console.log(msg);
      test.skip(true, msg);
    }
    for (const r of results.slice(0, 3)) expect.soft(r.p95, `${r.label} p95 (ms)`).toBeLessThan(16);
    expect.soft(results[3].p95, `${results[3].label} p95 (ms)`).toBeLessThan(50);
  } finally {
    await o.close();
  }
});
