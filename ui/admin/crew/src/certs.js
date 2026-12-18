// Cert expiry chips and the assignability hint. The server decides (crew plugin, DD-10);
// these only colour and explain: expired = red, inside SOON days = amber, else fine. A
// member whose cert expires before (or on) a run's day cannot be assigned to that run.
export const SOON = 30;
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const ms = (d) => Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10));

/** Whole days from `now` to `day` (negative = past); NaN when either is not a day. */
export const daysTo = (day, now) => (DAY.test(day ?? '') && DAY.test(now ?? '') ? Math.round((ms(day) - ms(now)) / 864e5) : NaN);

/** 'expired' | 'soon' | 'ok' | 'none' (no expiry on file). */
export function certState(expires, now) {
  const d = daysTo(expires, now);
  if (Number.isNaN(d)) return 'none';
  return d < 0 ? 'expired' : d <= SOON ? 'soon' : 'ok';
}

/** Chip text: "CPR: expired 3 days ago" / "CPR: 12 days left" / "CPR: to 2027-06-01". */
export function chipText(label, expires, now) {
  const d = daysTo(expires, now);
  if (Number.isNaN(d)) return `${label}: no expiry on file`;
  if (d < 0) return `${label}: expired ${-d} day${d === -1 ? '' : 's'} ago`;
  if (d === 0) return `${label}: expires today`;
  if (d <= SOON) return `${label}: ${d} day${d === 1 ? '' : 's'} left`;
  return `${label}: to ${expires}`;
}

/** The first cert that blocks `m` on `runDay` (expires on or before it), or null. */
export const blocker = (m, runDay) => m.certs.find((c) => !(daysTo(c.expires, runDay) > 0)) ?? null;
