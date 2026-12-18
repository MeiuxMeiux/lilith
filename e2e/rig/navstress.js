// NAV-PERF stress fixture + in-page probe. stressDoc() rewrites the server's own nav
// document (served to the shell through page.route, no app change) to 200 entries in one
// space: groups, "Top/Sub" sub-groups, a 40-entry group whose overflow ("More") has the
// filter field, perms on some entries (every perm granted: the shell lists what it gets).
// arm()/take() run IN the page: arm listens for the next real (Playwright) input event;
// take() resolves once the UI shows the result and returns timings from event.timeStamp
// (vsync idle before the next frame is not busy time; that frame's paint is).

export const USER = 'navperf';
export const STORE = `lilith.admin.nav.v1:${USER}`; // ui/admin/shell/src/rail.js storageKey()
const MORE = ['Campaign', 'Referral', 'Coupon', 'Affiliate'];
const LAYOUT = [
  ['Home', 4], ['Content', 6], ['Content/Media', 30], ['Content/Pages', 20], ['Growth', 40],
  ['Build & Release', 30], ['Fleet', 30], ['Settings', 20], ['Plugins', 20],
];

/** 200 nav entries (all enabled, one tag the server really serves). */
export function stressPanels(tag) {
  const out = [];
  for (const [group, n] of LAYOUT) {
    for (let i = 0; i < n; i++) {
      const top = group.split('/')[0].toLowerCase().replace(/[^a-z]+/g, '');
      const word = group === 'Growth' ? MORE[i % MORE.length] : group.split('/').pop();
      out.push({
        id: `${top}-${out.length}`, label: `${word} ${i + 1}`, tag, group, space: 'ops', enabled: true, order: i,
        ...(i % 3 === 0 ? { perm: `nocturne_${top}.view` } : {}), ...(i % 7 === 0 ? { badge: String(i) } : {}),
      });
    }
  }
  return out;
}

/** The real document with its panels, spaces and user replaced (perms: everything). */
export function stressDoc(real) {
  const tag = (real.panels ?? []).find((p) => p.enabled !== false && p.tag)?.tag ?? 'li-skin-builder';
  return {
    ...real, user: USER, perms: ['*'], rail: false, landing: 'ops',
    spaces: [{ id: 'ops', label: 'Operations' }], panels: stressPanels(tag),
  };
}

/** Growth's overflow list (registry OVERFLOW = 8 stay in the group). */
export const moreLabels = () => stressPanels('li-x').filter((p) => p.group === 'Growth').slice(8).map((p) => p.label);

/** One keystroke per run: type or delete one character. */
export const WARMQ = ['1', '', 'a', '']; // warm-ups (untimed), ending empty
export const QUERIES = ['c', 'ca', 'cam', 'ca', 'c', 'co', 'cou', 'co', 'c', '', 'r', 're', 'r', '', 'a', 'af', 'a', '', '1', ''];

export const p95 = (xs) => [...xs].sort((a, b) => a - b)[Math.ceil(xs.length * 0.95) - 1];
export const round = (x) => Math.round(x * 10) / 10;

/** In page: arm a one-shot capture listener for `event`; the sample settles once `until`
 * holds. Settling runs in a window bubble listener for `settle` (default `event`; `input`
 * for typing, whose text lands after keydown), i.e. after every handler on the path, then
 * drains microtasks (the framework flush). It never waits on a timer: Chromium runs the
 * first timer after input only once the next frame has rendered, which would bill the
 * vsync idle (~10 ms) as busy. If the UI is not there yet it falls back to timer polling,
 * counted (`late`) and printed, so a real deferral still shows in the number. */
export function arm({ event, until, arg, settle = event }) {
  const shell = document.querySelector('li-admin-shell').shadowRoot;
  const nav = () => shell.querySelector('li-admin-nav').shadowRoot;
  const pal = shell.querySelector('li-command-palette');
  const field = () => pal.shadowRoot?.querySelector('input.field');
  const checks = {
    rail: () => !!nav().querySelector('ul.rail') === arg,
    group: () => nav().querySelector(`[data-key="${arg.key}"]`)?.getAttribute('aria-expanded') === String(arg.open),
    filter: () => nav().querySelectorAll(`#${arg.id} > ul > li:not([hidden])`).length === arg.n, // rows stay mounted
    palette: () => !!field() && pal.shadowRoot.activeElement === field() && field().getBoundingClientRect().height > 0,
    shut: () => !field(),
  };
  const ok = checks[until];
  const next = (f) => new Promise((r) => f(r));
  const posted = (r) => { const c = new MessageChannel(); c.port1.onmessage = () => r(); c.port2.postMessage(0); };
  window.__probe = new Promise((done, fail) => {
    document.addEventListener(event, (e) => {
      const t0 = e.timeStamp; // the input event's own time, on the performance.now() clock
      let started = false;
      const finish = async () => {
        if (started) return;
        started = true;
        for (let i = 0; i < 100 && !ok(); i++) await Promise.resolve(); // framework flush
        let late = 0;
        while (!ok()) {
          if (++late > 500) return fail(new Error(`${until}: UI never showed the result`));
          await next((r) => setTimeout(r, 0));
        }
        nav().querySelector('nav').getBoundingClientRect(); // force style + layout now
        const t1 = performance.now();
        await next(requestAnimationFrame);
        const t2 = performance.now();
        await next(posted); // runs after that frame's paint on the main thread
        const t3 = performance.now();
        done({ busy: t1 - t0 + (t3 - t2), work: t1 - t0, frame: t3 - t0, late: late > 0 });
      };
      window.addEventListener(settle, finish, { once: true }); // bubble: after every handler
      setTimeout(finish, 0); // only if a handler stopped propagation of `settle`
    }, { capture: true, once: true });
  });
}

/** In page: the armed probe's result. */
export const take = () => window.__probe;

/** In page: every element under the shell (open shadow roots too) with a transition or
 * animation duration above 0; [] when reduced motion is honoured. */
export function moving() {
  const out = [];
  const secs = (v) => v.split(',').map((s) => parseFloat(s) * (s.trim().endsWith('ms') ? 0.001 : 1));
  const walk = (root) => {
    for (const el of root.querySelectorAll('*')) {
      const cs = getComputedStyle(el);
      const t = secs(cs.transitionDuration).some((s) => s > 0);
      const a = cs.animationName !== 'none' && secs(cs.animationDuration).some((s) => s > 0);
      if (t || a) out.push(`${el.localName}${el.className ? '.' + String(el.className).split(' ')[0] : ''} ${t ? 'transition ' + cs.transitionDuration : ''}${a ? ' animation ' + cs.animationDuration : ''}`.trim());
      if (el.shadowRoot) walk(el.shadowRoot);
    }
  };
  walk(document.querySelector('li-admin-shell').shadowRoot);
  return [...new Set(out)];
}

/** NAV_PERF_PROFILE=1: trace `n` runs of `act`; per run: elements restyled, layout objects
 * (dirty/total) and style/layout ms. Counts are load-independent, unlike the timings. */
export async function traced(browser, page, label, act, n = 6) {
  await browser.startTracing(page, { categories: ['devtools.timeline'] });
  for (let i = 0; i < n; i++) await act();
  const { traceEvents } = JSON.parse(String(await browser.stopTracing()));
  const s = { styled: 0, styleMs: 0, dirty: 0, total: 0, layoutMs: 0 };
  for (const e of traceEvents) {
    if (e.ph !== 'X') continue;
    if (e.name === 'UpdateLayoutTree') (s.styled += e.args?.elementCount ?? 0), (s.styleMs += e.dur / 1000);
    if (e.name === 'Layout') (s.dirty += e.args?.beginData?.dirtyObjects ?? 0), (s.total += e.args?.beginData?.totalObjects ?? 0), (s.layoutMs += e.dur / 1000);
  }
  const per = (k) => round(s[k] / n);
  console.log(`nav-perf trace (${label}, per run): restyled ${per('styled')} el, ${per('styleMs')} ms; layout ${per('dirty')}/${per('total')} obj, ${per('layoutMs')} ms`);
}
