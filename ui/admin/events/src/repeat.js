// Repeat nights: copies of a saved event weekly or every two weeks, 2 to 12 times, at the
// same wall-clock start (and end) in the event's zone, so DST never moves a local time. The
// copies are private drafts made through the create route, one at a time; the first
// failure stops the run and the result says which dates exist.
import { create, event } from './api.js';
import { shift, wall } from './zone.js';

export const EVERY = [
  { value: '7', label: 'Weekly' },
  { value: '14', label: 'Every two weeks' },
];
export const COUNTS = Array.from({ length: 11 }, (_, n) => String(n + 2)); // 2..12
export const MIN = 2;
export const MAX = 12;

/** The copies to make: `count` events, each `every` days after the one before. */
export function plan(e, every = 7, count = 4) {
  const x = event(e);
  const n = Math.trunc(Number(count));
  const step = Number(every) === 14 ? 14 : 7;
  if (!(n >= MIN && n <= MAX)) return [];
  return Array.from({ length: n }, (_, k) => {
    const days = step * (k + 1);
    const starts = shift(x.starts_at, x.tz, days);
    const ends = x.ends_at === null ? null : shift(x.ends_at, x.tz, days);
    return { ...x, id: '', starts_at: starts, ends_at: ends, status: 'draft', public: false };
  });
}

/** The local date (YYYY-MM-DD) of `e` in `tz`. */
const day = (ms, tz) => wall(ms, tz).date;

/** Titles of existing events on the same local date as `c` (in c's zone). */
export const clashes = (c, all) => all.filter((o) => o.id !== c.id && day(o.starts_at, c.tz) === day(c.starts_at, c.tz)).map((o) => o.title);

/** Create each copy in turn. -> {made: [Event], failed: {e, err} | null, left: [Event]} */
export async function repeat(api, copies, onmade = () => {}) {
  const made = [];
  for (let k = 0; k < copies.length; k++) {
    try {
      const c = { ...copies[k] };
      c.id = await create(api, c);
      made.push(c);
      onmade(c);
    } catch (err) {
      if (err?.status === 403) throw err;
      return { made, failed: { e: copies[k], err }, left: copies.slice(k + 1) };
    }
  }
  return { made, failed: null, left: [] };
}

/** Zone choices: every zone already used (sorted), the event's own first. */
export function zones(all, own = '') {
  const set = new Set(all.map((e) => e.tz).filter(Boolean));
  set.delete(own);
  return [...(own ? [own] : []), ...[...set].sort()];
}
