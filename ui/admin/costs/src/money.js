// Integer money and threshold math (K1-08 ledger shapes). Money is integer micro-dollars
// end to end; it is turned into cents once, at display time, rounding down. Products go
// through BigInt so no sum or ratio ever touches a float. Badges: below 70% ok, then
// 70 / 90 / 100 (over). A zero limit with zero use is ok; any use against zero is over.

export const THRESHOLDS = [70, 90, 100];
const big = (v) => BigInt(Number.isSafeInteger(v) && v >= 0 ? v : 0);

/** A safe non-negative integer, or 0. */
export const count = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);

/** Micro-dollars -> whole cents, rounded down (never overstate spend headroom). */
export const cents = (micros) => Number(big(micros) / 10_000n);

/** Whole cents -> "$1,234.05". */
export function dollars(c) {
  const n = count(c);
  return `$${Math.floor(n / 100).toLocaleString('en-US')}.${String(n % 100).padStart(2, '0')}`;
}

/** 1234567 -> "1,234,567". */
export const num = (n) => count(n).toLocaleString('en-US');

/** Whole percent of `limit` used, rounded down (0 when nothing is allowed or used). */
export function percent(used, limit) {
  const u = big(used);
  const l = big(limit);
  if (l === 0n) return u === 0n ? 0 : 100;
  return Number((u * 100n) / l);
}

/** Highest threshold reached: 0 (ok), 70, 90 or 100. Exact integer compare, no rounding. */
export function level(used, limit) {
  const u = big(used);
  const l = big(limit);
  if (l === 0n) return u === 0n ? 0 : 100;
  let hit = 0;
  for (const t of THRESHOLDS) if (u * 100n >= l * BigInt(t)) hit = t;
  return hit;
}

const LABELS = { 0: 'Under 70%', 70: 'Reached 70%', 90: 'Reached 90%', 100: 'At or over limit' };
const STATES = { 0: 'ok', 70: 'notice', 90: 'warn', 100: 'over' };

/** Badge for a meter: `{ level, state, label }`. */
export function badge(used, limit) {
  const l = level(used, limit);
  return { level: l, state: STATES[l], label: LABELS[l] };
}
