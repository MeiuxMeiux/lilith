// Live seats-left island (DD-07) over any `<span data-island="runs-seats" data-run="<id>">`
// on the trip list, a trip page or the stepper. The server markup shows the count at render
// time; this refreshes it from GET /p/runs/api/runs every 30 s while the tab is visible.
// No data-run = the next open trip. data-show="price" writes the price line instead.
// One shared fetch per tick for every seats island on the page. Never shows identities.
import { API, priceLabel, runs, seatsLabel } from './runs-api.js';

export const EVERY = 30_000;
let pending = null;
const subs = new Set();
let timer = 0;

/** One GET for every island on the page; resolves the cleaned answer or null. */
export function summary(force = false) {
  if (pending && !force) return pending;
  pending = fetch(API + 'runs', { credentials: 'same-origin', headers: { accept: 'application/json' } })
    .then((r) => (r.ok ? r.json() : null)).then((j) => (j?.ok ? runs(j.data) : null)).catch(() => null);
  return pending;
}

/** The run an element is about: its data-run, else the soonest open one. */
export const pick = (s, el) => (el.dataset.run ? s.runs.find((r) => r.id === el.dataset.run) : s.runs.find((r) => r.open)) || null;

export function paint(el, s) {
  const r = s && s.enabled ? pick(s, el) : null;
  if (!r) { el.dataset.state = 'off'; return null; }
  const show = el.dataset.show === 'price' ? priceLabel(r.price, s.currency) : seatsLabel(r.left, r.seats);
  if (el.textContent !== show) el.textContent = show;
  el.dataset.state = r.left <= 0 ? 'full' : r.left <= 2 ? 'low' : 'open';
  el.dataset.left = String(r.left);
  return r;
}

const tick = async () => {
  if (typeof document !== 'undefined' && document.hidden) return;
  const s = await summary(true);
  for (const f of subs) f(s);
};

/** Subscribe `f(summary)` to the shared refresh; returns the unsubscribe. */
export function watch(f) {
  subs.add(f);
  if (!timer) timer = setInterval(tick, EVERY);
  return () => { subs.delete(f); if (!subs.size) { clearInterval(timer); timer = 0; } };
}

export default async function seats(el) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  el.setAttribute('aria-live', 'polite');
  const r = paint(el, await summary());
  watch((s) => paint(el, s));
  return r;
}

/** Tests only: forget the shared fetch and stop the timer. */
export function reset() { pending = null; subs.clear(); clearInterval(timer); timer = 0; }
