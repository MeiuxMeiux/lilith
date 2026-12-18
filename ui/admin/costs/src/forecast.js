// Month-end forecast: a straight line from the month's start through what is used now,
// extended to the month's end (UTC, the ledger's own month windows). Pure integer math on
// a clock the caller passes in, so a fixed `now` always gives the same answer.

export const MONTH = /^(\d{4})-(0[1-9]|1[0-2])$/;

/** `2026-11` -> `{ start, end }` in epoch ms (UTC), or null. */
export function bounds(month) {
  const m = MONTH.exec(String(month ?? ''));
  if (!m) return null;
  const y = Number(m[1]);
  const i = Number(m[2]) - 1;
  return { start: Date.UTC(y, i, 1), end: Date.UTC(y, i + 1, 1) };
}

/** The `YYYY-MM` (UTC) holding `ms`. */
export function monthOf(ms) {
  const d = new Date(ms);
  return `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}`;
}

/**
 * Forecast use at month end: `floor(used * monthLength / elapsed)`. Before the month
 * starts or after it ends the forecast is just `used` (nothing left to extrapolate).
 */
export function forecast(used, now, month) {
  const b = bounds(month);
  const u = Number.isSafeInteger(used) && used > 0 ? used : 0;
  if (!b || !Number.isSafeInteger(now) || now <= b.start || now >= b.end) return u;
  const v = (BigInt(u) * BigInt(b.end - b.start)) / BigInt(now - b.start);
  return v > BigInt(Number.MAX_SAFE_INTEGER) ? Number.MAX_SAFE_INTEGER : Number(v);
}

/** Share of the month gone, in whole percent (for the "today" mark on charts). */
export function elapsed(now, month) {
  const b = bounds(month);
  if (!b || now <= b.start) return 0;
  if (now >= b.end) return 100;
  return Math.floor(((now - b.start) * 100) / (b.end - b.start));
}
