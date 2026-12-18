// Hand-drawn SVG sparkline (no chart lib): totals and uniques per day over the range, gaps
// filled with 0. Long ranges fold into at most MAX buckets (sums) so 400 days stay legible.
// Pure: returns path data for a 0..W x 0..H viewBox; the component draws it.
import { days } from './range.js';

export const W = 300;
export const H = 60;
export const MAX = 100;
const PAD = 2;

/** One value per day of `range` (0 where the server had no row). */
export function series(summary, range) {
  const by = new Map(summary.days.map((d) => [d.day, d]));
  return days(range).map((day) => ({ day, n: by.get(day)?.n ?? 0, uniques: by.get(day)?.uniques ?? 0 }));
}

/** Fold a series into <= MAX buckets of consecutive days, summed. */
export function fold(s, max = MAX) {
  if (s.length <= max) return s;
  const size = Math.ceil(s.length / max);
  const out = [];
  for (let i = 0; i < s.length; i += size) {
    const part = s.slice(i, i + size);
    out.push({ day: part[0].day, n: part.reduce((t, d) => t + d.n, 0), uniques: part.reduce((t, d) => t + d.uniques, 0) });
  }
  return out;
}

const fmt = (v) => String(Math.round(v * 10) / 10);

/** Polyline path for one key, scaled to `top` (shared so uniques sit under totals). */
function line(pts, key, top) {
  if (!pts.length) return '';
  const y = (v) => H - PAD - (top ? (v / top) * (H - 2 * PAD) : 0);
  if (pts.length === 1) return `M0 ${fmt(y(pts[0][key]))}H${W}`; // one day: a level line
  const dx = W / (pts.length - 1);
  return pts.map((p, i) => `${i ? 'L' : 'M'}${fmt(i * dx)} ${fmt(y(p[key]))}`).join('');
}

/** Everything the sparkline draws: two paths, the peak, the bucket size in days. */
export function spark(summary, range) {
  const s = series(summary, range);
  const pts = fold(s);
  const top = Math.max(0, ...pts.map((p) => p.n));
  return { total: line(pts, 'n', top), uniques: line(pts, 'uniques', top), top, points: pts.length, per: pts.length ? Math.ceil(s.length / pts.length) : 1 };
}
