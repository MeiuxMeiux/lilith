// Hero windows island (DD-07): the hero art is a CSS background on .li-hero; this lays a row
// of window marks over it, one per seat on the next open trip, lit for each seat still free
// (`data-free`), so the windows fill as the trip fills. Server markup:
// `<div class="li-hero-windows" data-island="runs-hero" aria-hidden="true"></div>` inside the
// hero. Booking off or no open trip = a still frame: the default window count, none lit,
// data-state="still". Classes and data attributes only (no inline style): the skin paints.
import { seatsLabel } from './runs-api.js';
import { pick, summary, watch } from './runs-seats.js';

export const STILL = 10;

export function frame(el, s) {
  const r = s && s.enabled ? pick(s, el) : null;
  const n = Math.min(r ? r.seats : STILL, 24);
  while (el.children.length < n) el.append(Object.assign(document.createElement('span'), { className: 'li-hero-window' }));
  while (el.children.length > n) el.lastChild.remove();
  [...el.children].forEach((w, i) => w.toggleAttribute('data-free', !!r && i < r.left));
  el.dataset.state = r ? (r.left <= 0 ? 'full' : 'live') : 'still';
  if (r) el.dataset.label = seatsLabel(r.left, r.seats); else delete el.dataset.label;
  return r;
}

export default async function hero(el) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  frame(el, null);
  const r = frame(el, await summary());
  if (r) watch((s) => frame(el, s));
  return r;
}
