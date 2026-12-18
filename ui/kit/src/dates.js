// Calendar-date helpers for li-calendar / li-date: plain ISO `YYYY-MM-DD` strings, computed in
// UTC so no local zone or DST shift can move a day. Pure; no Date leaks out of this module.
const pad = (n) => String(n).padStart(2, '0');
const RE = /^(\d{4})-(\d{2})-(\d{2})$/;

/** ISO string -> UTC Date, or null when malformed or not a real day (2026-02-30). */
export function parse(s) {
  const m = RE.exec(String(s ?? '').trim());
  if (!m) return null;
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3]));
  return d.getUTCMonth() === +m[2] - 1 ? d : null;
}

/** UTC Date -> ISO string. */
export const iso = (d) => `${String(d.getUTCFullYear()).padStart(4, '0')}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`;

/** Today in the visitor's zone, as ISO. */
export function today(now = new Date()) {
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

export function addDays(s, n) {
  const d = parse(s);
  d.setUTCDate(d.getUTCDate() + n);
  return iso(d);
}

/** Same day n months on, clamped to the target month's end (Jan 31 + 1 = Feb 28). */
export function addMonths(s, n) {
  const d = parse(s);
  const t = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + n, 1));
  const end = new Date(Date.UTC(t.getUTCFullYear(), t.getUTCMonth() + 1, 0)).getUTCDate();
  t.setUTCDate(Math.min(d.getUTCDate(), end));
  return iso(t);
}

/** 0 = Sunday. */
export const weekday = (s) => parse(s).getUTCDay();

/** Weeks (arrays of 7 ISO strings, null outside the month) for the month holding `s`. */
export function monthGrid(s, firstDay = 0) {
  const d = parse(s);
  const y = d.getUTCFullYear();
  const m = d.getUTCMonth();
  const days = new Date(Date.UTC(y, m + 1, 0)).getUTCDate();
  const lead = (new Date(Date.UTC(y, m, 1)).getUTCDay() - firstDay + 7) % 7;
  const cells = [...Array(lead).fill(null), ...Array.from({ length: days }, (_, i) => iso(new Date(Date.UTC(y, m, i + 1))))];
  while (cells.length % 7) cells.push(null);
  return Array.from({ length: cells.length / 7 }, (_, w) => cells.slice(w * 7, w * 7 + 7));
}

/** Comma/space separated ISO list -> Set of valid days. */
export const dayset = (v) => new Set(String(v ?? '').split(/[\s,]+/).filter((x) => parse(x)));

const fmt = (locale, o) => new Intl.DateTimeFormat(locale || undefined, { timeZone: 'UTC', ...o });
/** "December 2026" */
export const monthLabel = (s, locale) => fmt(locale, { month: 'long', year: 'numeric' }).format(parse(s));
/** "Saturday, December 5, 2026" */
export const longLabel = (s, locale) =>
  fmt(locale, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' }).format(parse(s));
/** Narrow + long weekday names, starting at firstDay. */
export function weekdays(locale, firstDay = 0) {
  const base = Date.UTC(2023, 0, 1); // a Sunday
  return Array.from({ length: 7 }, (_, i) => {
    const d = new Date(base + ((i + firstDay) % 7) * 864e5);
    return { short: fmt(locale, { weekday: 'short' }).format(d), long: fmt(locale, { weekday: 'long' }).format(d) };
  });
}

/** Zone name as plain text: "America/New_York" -> "Eastern Standard Time" (fallback: the id). */
export function zoneLabel(tz, locale, at = new Date()) {
  if (!tz) return '';
  try {
    const p = new Intl.DateTimeFormat(locale || undefined, { timeZone: tz, timeZoneName: 'long' }).formatToParts(at);
    return p.find((x) => x.type === 'timeZoneName')?.value || tz;
  } catch {
    return tz;
  }
}
