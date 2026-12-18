// Date ranges for the visits panel: ISO `YYYY-MM-DD` days (kit dates.js, UTC math), both
// ends included. Presets count back from today; a custom range is clamped to the 400 days
// the server keeps and flipped when the ends are swapped. Pure.
import { addDays, parse, today } from '../../../kit/src/dates.js';

export const KEEP = 400; // days of dailies the server keeps (visits retention default)
export const PRESETS = [
  { value: '7', label: '7 days' },
  { value: '30', label: '30 days' },
  { value: '90', label: '90 days' },
  { value: '365', label: 'Year' },
  { value: 'custom', label: 'Custom' },
];

/** Whole days from `a` to `b` (b - a). */
export const span = (a, b) => Math.round((parse(b) - parse(a)) / 864e5);

/** The last `n` days ending on `end` (default today). */
export function last(n, end = today()) {
  const k = Math.min(Math.max(1, Math.floor(Number(n)) || 1), KEEP);
  return { from: addDays(end, 1 - k), to: end };
}

/** A custom range made valid: real days, ordered, not past `end`, at most KEEP days long. */
export function clamp(from, to, end = today()) {
  let a = parse(from) ? from : '';
  let b = parse(to) ? to : '';
  if (!a && !b) return last(30, end);
  a ||= b;
  b ||= a;
  if (a > b) [a, b] = [b, a];
  if (b > end) b = end;
  if (a > b) a = b;
  if (span(a, b) >= KEEP) a = addDays(b, 1 - KEEP);
  return { from: a, to: b };
}

/** The range for a preset value or a custom pair. */
export const pick = (preset, from, to, end = today()) => (preset === 'custom' ? clamp(from, to, end) : last(preset, end));

/** Every day in the range, oldest first. */
export function days(r) {
  const out = [];
  const n = span(r.from, r.to);
  for (let i = 0; i <= n; i++) out.push(addDays(r.from, i));
  return out;
}
