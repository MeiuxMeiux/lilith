// Wall time in an IANA zone <-> epoch milliseconds, through Intl only (no tz data shipped).
// The server stores `starts_at` in ms and the zone by name; the panel edits a date
// (YYYY-MM-DD, li-date) and a time (HH:MM, li-time) as they read in that zone.

const fmts = new Map();
function fmt(tz) {
  if (!fmts.has(tz)) {
    fmts.set(tz, new Intl.DateTimeFormat('en-US', {
      timeZone: tz, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit',
    }));
  }
  return fmts.get(tz);
}

/** True when the runtime knows this zone name. */
export function known(tz) {
  try {
    fmt(String(tz ?? ''));
    return !!tz;
  } catch {
    fmts.delete(tz);
    return false;
  }
}

/** The browser's own zone, or UTC. */
export const here = () => {
  const z = Intl.DateTimeFormat().resolvedOptions().timeZone;
  return known(z) ? z : 'UTC';
};

const pad = (n) => String(n).padStart(2, '0');

/** {date, time} as the instant `ms` reads on a wall clock in `tz`. */
export function wall(ms, tz) {
  const p = Object.fromEntries(fmt(tz).formatToParts(new Date(ms)).map((x) => [x.type, x.value]));
  return { date: `${p.year}-${p.month}-${p.day}`, time: `${pad(+p.hour % 24)}:${p.minute}` };
}

const asUtc = (date, time) => {
  const [y, m, d] = date.split('-').map(Number);
  const [h, mi] = time.split(':').map(Number);
  return Date.UTC(y, m - 1, d, h, mi);
};
/** How far `tz` is ahead of UTC at instant `ms`, in ms. */
const offset = (ms, tz) => {
  const w = wall(ms, tz);
  return asUtc(w.date, w.time) - Math.floor(ms / 60000) * 60000;
};

/**
 * The instant a wall clock in `tz` shows `date` `time`; null on a bad date or time.
 * In a DST gap the later offset wins (02:30 on a spring-forward day becomes 03:30).
 */
export function epoch(date, time, tz) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date ?? '') || !/^([01]\d|2[0-3]):[0-5]\d$/.test(time ?? '')) return null;
  const guess = asUtc(date, time);
  if (!Number.isFinite(guess) || new Date(guess).toISOString().slice(0, 10) !== date) return null;
  const first = guess - offset(guess, tz);
  const again = guess - offset(first, tz);
  return again === first ? first : Math.max(first, again);
}

/** The same wall time `days` later in `tz` (a weekly night stays at its hour over DST). */
export function shift(ms, tz, days) {
  const w = wall(ms, tz);
  const [y, m, d] = w.date.split('-').map(Number);
  const n = new Date(Date.UTC(y, m - 1, d + days));
  return epoch(`${n.getUTCFullYear()}-${pad(n.getUTCMonth() + 1)}-${pad(n.getUTCDate())}`, w.time, tz);
}

/** A short readable date and time for a row: "Sat 12 Dec, 22:00". */
export function when(ms, tz) {
  if (!Number.isFinite(ms) || !known(tz)) return '';
  return new Intl.DateTimeFormat('en-GB', { timeZone: tz, weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }).format(new Date(ms));
}
