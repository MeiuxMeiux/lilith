// Booking stepper island (DD-07) over the server's `<section data-island="runs-book"
// data-csrf [data-run]>` on /book. The server markup says how to book without JS (it works
// as a plain page that lists trips). This loads GET runs + me, then walks trip -> kids ->
// requirements -> extras -> promo -> pay -> done (runs-steps.js, runs-pay.js) with one step
// on screen, a progress list, live seats, and the hold countdown once seats are held. When
// the hold runs out the seats go back and the stepper returns to the trip step. Booking off
// (enabled false) = the server markup stays, with a plain-words line. DD-05X: the step
// chunks are lazy `import()`s (steps with the data on mount, pay in the background) so the
// island's own graph stays inside the 24 kB budget.
import { call, me as household, countdown, ERR, release, run as clean, runs } from './runs-api.js';
import { h, status } from './household-ui.js';

const CHUNKS = { steps: () => import('./runs-steps.js'), pay: () => import('./runs-pay.js') };
/** [key, label, chunk]: each step renders through the export named `key` of its chunk. */
export const STEPS = [['trip', 'Trip', 'steps'], ['kids', 'Kids', 'steps'], ['requirements', 'Checks', 'steps'], ['extras', 'Extras', 'pay'], ['promo', 'Promo', 'pay'], ['pay', 'Pay', 'pay'], ['done', 'Done', 'pay']];

export default async function book(el, { now = () => Date.now(), away = (u) => location.assign(u) } = {}) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  const got = {};
  const load = (k) => (got[k] ? Promise.resolve(got[k]) : CHUNKS[k]().then((x) => (got[k] = x)));
  const [a, m] = await Promise.all([call(el, 'GET', 'runs'), household(el), load('steps').catch(() => null)]);
  const line = (t) => {
    el.dataset.state = 'refused';
    (el.querySelector('.li-hh-status') || el.appendChild(status())).textContent = t;
    return null;
  };
  if (a.t) return line(a.t);
  const s = runs(a.j);
  if (!s.enabled) return line(ERR.disabled);
  if (m.t) return line(m.t);
  if (!got.steps) return line('Booking could not load. Check your connection and reload the page.');
  load('pay').catch(() => null);
  const me = { kids: (Array.isArray(m.j.dependents) ? m.j.dependents : []).filter((d) => d && typeof d.id === 'string').map((d) => ({ id: d.id, name: String(d.display_name || 'Unnamed').slice(0, 60) })) };
  const say = status();
  const clock = h('p', { className: 'li-runs-hold', hidden: true, attrs: { role: 'timer', 'aria-live': 'off' } });
  const prog = h('ol', { className: 'li-runs-progress', attrs: { 'aria-label': 'Booking steps' } }, ...STEPS.map(([k, label]) => h('li', { textContent: label, attrs: { 'data-step': k } })));
  const stage = h('div', { className: 'li-runs-stage', tabIndex: -1 });
  const back = h('button', { type: 'button', className: 'li-hh-btn li-hh-quiet', textContent: 'Start over', hidden: true });
  let at = -1;
  let tick = 0;
  const c = {
    el, s, me, now, run: null, kids: [], seats: [], booking: '', until: 0, quote: null, state: '',
    say: (t) => { say.textContent = t; return null; },
    next: () => show(at + 1),
    away,
    hold(seats, until) {
      c.seats = seats;
      c.booking = seats[0] || ''; // the DD-08 booking routes key off the first held seat
      c.until = until;
      clearInterval(tick);
      const paint = () => {
        if (!c.booking || at >= STEPS.length - 1) { clock.hidden = true; return clearInterval(tick); }
        if (now() >= c.until) return expire();
        clock.hidden = false;
        clock.textContent = `Seats held for ${countdown(c.until, now())}`;
      };
      tick = setInterval(paint, 1000);
      paint();
    },
    async sign(row, slug, kid, reload) {
      const box = h('section', { className: 'li-runs-sign', attrs: { 'data-slug': slug, 'data-csrf': el.dataset.csrf || '', 'data-dependents': JSON.stringify([kid]) } });
      row.append(box);
      const w = await import('./waiver.js').catch(() => null);
      if (!w) return c.say('The waiver could not load. Sign it on the waiver page, then press Check again.');
      await w.default(box);
      box.addEventListener('click', (e) => e.target.closest?.('button') && setTimeout(reload, 0));
    },
  };
  const expire = async () => {
    clearInterval(tick);
    clock.hidden = true;
    c.booking = ''; c.seats = []; c.kids = []; c.quote = null;
    const r = c.run && (await call(el, 'GET', `runs/${c.run.id}`));
    if (r && !r.t) c.run = clean(r.j);
    show(c.run ? 1 : 0);
    c.say(ERR.hold_expired);
  };
  const show = (i) => {
    at = Math.max(0, Math.min(i, STEPS.length - 1));
    el.dataset.step = STEPS[at][0];
    el.dataset.state = at === STEPS.length - 1 ? 'done' : 'ready';
    for (const li of prog.children) li.toggleAttribute('aria-current', li.dataset.step === STEPS[at][0]);
    say.textContent = '';
    back.hidden = !c.booking || at === STEPS.length - 1;
    const [k, , part] = STEPS[at];
    const paint = (x) => {
      if (STEPS[at][0] !== k) return;
      stage.replaceChildren(x[k](c));
      stage.focus?.({ preventScroll: true });
    };
    if (got[part]) return paint(got[part]);
    stage.replaceChildren();
    load(part).then(paint, () => c.say('This step could not load. Check your connection and reload the page.'));
  };
  back.addEventListener('click', async () => {
    if (c.seats.length) await release(el, c.seats);
    clearInterval(tick);
    clock.hidden = true;
    Object.assign(c, { booking: '', seats: [], kids: [], quote: null, run: null });
    show(0);
  });
  el.replaceChildren(h('div', { className: 'li-runs' }, prog, clock, stage, say, back));
  el.dataset.state = 'ready';
  const pre = el.dataset.run && s.runs.find((r) => r.id === el.dataset.run && r.open);
  if (pre) {
    const d = await call(el, 'GET', `runs/${pre.id}`);
    if (!d.t) c.run = clean(d.j);
  }
  show(c.run ? 1 : 0);
  return c;
}
