// Owner overview (A1-06): five numbers summed from the same report tables the other views show
// (so they always agree), plus the next five trips from the runs admin route.
// GET /p/runs/api/admin/runs?from=YYYY-MM-DD&to=YYYY-MM-DD -> { ok, data: { runs: [{ id, title,
//   starts, tz, seats, held, booked, cancelled }] } }
import { R } from './api.js';

export const RUNS = '/p/runs/api/admin/runs';
const unwrap = (v) => (v && typeof v === 'object' && 'data' in v ? v.data : v);
const arr = (v) => (Array.isArray(v) ? v : []);
const n = (v) => (Number.isSafeInteger(v) ? v : 0);
const str = (v, k = 80) => (typeof v === 'string' ? v.slice(0, k) : '');

/** Raw { cols, rows } of a report (numbers kept as numbers). */
export async function raw(api, kind, w) {
  const t = unwrap(await api.get(`${R}/${kind}?from=${w.from}&to=${w.to}`)) ?? {};
  return { cols: arr(t.cols).filter((c) => typeof c === 'string'), rows: arr(t.rows).filter(Array.isArray) };
}
const sum = (t, ...cols) => t.rows.reduce((a, r) => a + cols.reduce((b, c) => b + n(r[t.cols.indexOf(c)]), 0), 0);
const live = (t) => ({ ...t, rows: t.rows.filter((r) => !n(r[t.cols.indexOf('cancelled')])) });

/** The tiles from the five tables: { seats, money, due, dueSeats, checks, waiting }. */
export function totals({ runs, revenue, balances, checks, waitlist }) {
  return {
    seats: sum(live(runs), 'held', 'pending', 'confirmed'),
    money: sum(revenue, 'cents'),
    due: sum(balances, 'due_cents'),
    dueSeats: balances.rows.length,
    checks: checks.rows.length,
    waiting: sum(waitlist, 'waiting', 'offered'),
  };
}
export const KINDS = ['runs', 'revenue', 'balances', 'checks', 'waitlist'];

/** The next `k` trips that are not cancelled and start at or after `nowMs`, soonest first. */
export function nextTrips(v, nowMs, k = 5) {
  return arr(unwrap(v)?.runs).filter((r) => typeof r?.id === 'string' && r.cancelled !== true && n(r.starts) >= nowMs)
    .map((r) => ({ id: r.id, title: str(r.title) || 'Trip', starts: n(r.starts), tz: str(r.tz, 40) || 'UTC', seats: n(r.seats), taken: n(r.held) + n(r.booked) }))
    .sort((a, b) => a.starts - b.starts).slice(0, k);
}
const day = (ms) => new Date(ms).toISOString().slice(0, 10);

/** The tiles for the window `w` ({ from, to } ms); the next trips always look 120 days ahead. */
export async function overview(api, w, nowMs) {
  const [ts, trips] = await Promise.all([
    Promise.all(KINDS.map((k) => raw(api, k, w))),
    api.get(`${RUNS}?from=${day(nowMs)}&to=${day(nowMs + 120 * 864e5)}`),
  ]);
  return { totals: totals(Object.fromEntries(KINDS.map((k, i) => [k, ts[i]]))), trips: nextTrips(trips, nowMs) };
}

/** "Sun, Jan 10, 4:00 PM" in the trip's own zone. */
export const when = (ms, tz) => new Intl.DateTimeFormat('en-US', { timeZone: tz, weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(ms);
