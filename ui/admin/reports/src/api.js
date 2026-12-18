// Reports (DD-13). Runs tables come from the runs plugin; cert expiries from the crew roster;
// the audit view from the household access log (every profile view and change).
// GET {R}                         -> { ok, data: { kinds } }
// GET {R}/{kind}?from&to          -> { ok, data: { cols, rows } }   (cols ending _cents = money)
// GET {R}/{kind}.csv?from&to      -> CSV download (server-side, formula signs defused)
// GET /p/crew/api/roster          -> { members: [{ id, name, tier, certs: [{ kind, expires }] }], kinds }
// GET /p/household/api/admin/access?subject= -> { rows: [{ at, actor, subject, action, kind, reason }] }
import { certState, daysTo } from '../../crew/src/certs.js';

export const R = '/p/runs/api/admin/reports';
export const CREW = '/p/crew/api/roster';
export const AUDIT = '/p/household/api/admin/access';
const DAY = 864e5;

/** Panel views: each names the runs report kinds it shows, or a client-side source. */
export const VIEWS = [
  { value: 'overview', label: 'Overview', kinds: [] },
  { value: 'runs', label: 'Bookings', kinds: ['runs'] },
  { value: 'money', label: 'Money', kinds: ['revenue', 'paid', 'balances'] },
  { value: 'checks', label: 'Checks', kinds: ['checks', 'waivers'] },
  { value: 'waitlist', label: 'Waitlist', kinds: ['waitlist', 'noshows'] },
  { value: 'credits', label: 'Credits', kinds: ['credits'] },
  { value: 'certs', label: 'Certs', kinds: [] },
  { value: 'audit', label: 'Audit', kinds: [] },
];
export const TITLES = {
  runs: 'Bookings by run', revenue: 'Revenue by method', paid: 'Paid state by method', balances: 'Outstanding balances',
  checks: 'Outstanding checks', waivers: 'Waiver coverage', waitlist: 'Waitlist', noshows: 'No-shows',
  credits: 'Credits issued, used, expiring', certs: 'Cert expiries (expired or inside 30 days)', audit: 'Profile views and changes',
};
export const RANGES = [
  { value: 'week', label: 'Next 7 days' },
  { value: 'next', label: 'Next 90 days' },
  { value: 'past', label: 'Last 30 days' },
  { value: 'all', label: 'All' },
  { value: 'custom', label: 'Dates' },
];
const YMD = /^\d{4}-\d{2}-\d{2}$/;

/** { from, to } in ms for a range, from an ISO `now` day; custom = { from, to } days, both inclusive. */
export function win(range, now, c = {}) {
  const t = Date.parse(`${now}T00:00:00Z`);
  if (range === 'custom') {
    const a = YMD.test(c.from || '') ? Date.parse(`${c.from}T00:00:00Z`) : t;
    const b = YMD.test(c.to || '') ? Date.parse(`${c.to}T00:00:00Z`) : a;
    return { from: Math.min(a, b), to: Math.max(a, b) + DAY };
  }
  if (range === 'week') return { from: t, to: t + 7 * DAY };
  if (range === 'past') return { from: t - 30 * DAY, to: t + DAY };
  if (range === 'next') return { from: t, to: t + 90 * DAY };
  return { from: 0, to: Number.MAX_SAFE_INTEGER };
}
const qs = ({ from, to }) => `from=${from}&to=${to}`;
const unwrap = (v) => (v && typeof v === 'object' && 'data' in v ? v.data : v);
const arr = (v) => (Array.isArray(v) ? v : []);
const cell = (v) => (v === null || v === undefined ? '' : typeof v === 'object' ? '' : String(v).slice(0, 200));

/** Dollars from integer cents: 12000 -> "$120.00", -500 -> "-$5.00". */
export const money = (c) => (Number.isSafeInteger(c) ? `${c < 0 ? '-' : ''}$${(Math.abs(c) / 100).toFixed(2)}` : '');

/** A server table, cleaned: string cols, rows of display strings (money formatted). */
export function table(v) {
  const t = unwrap(v) ?? {};
  const cols = arr(t.cols).filter((c) => typeof c === 'string' && /^[a-z0-9_]{1,40}$/.test(c));
  const rows = arr(t.rows).filter(Array.isArray).map((r) => cols.map((c, i) => (/cents$/.test(c) ? money(r[i]) : cell(r[i]))));
  return { cols, rows };
}

export const csvUrl = (kind, range, now, c) => `${R}/${encodeURIComponent(kind)}.csv?${qs(win(range, now, c))}`;

export async function report(api, kind, range, now, c) {
  return table(await api.get(`${R}/${encodeURIComponent(kind)}?${qs(win(range, now, c))}`));
}

/** Every cert that is expired or inside 30 days, soonest first, from the crew roster. */
export async function certs(api, now) {
  const v = unwrap(await api.get(CREW)) ?? {};
  const label = Object.fromEntries(arr(v.kinds).map((k) => [cell(k?.kind), cell(k?.label) || cell(k?.kind)]));
  const rows = [];
  for (const m of arr(v.members)) {
    for (const c of arr(m?.certs)) {
      const st = certState(c?.expires, now);
      if (st === 'expired' || st === 'soon') rows.push([cell(m.name), m.tier === 'junior' ? 'junior' : 'adult', label[c.kind] ?? cell(c.kind), cell(c.expires), String(daysTo(c.expires, now)), st]);
    }
  }
  rows.sort((a, b) => Number(a[4]) - Number(b[4]));
  return { cols: ['member', 'tier', 'cert', 'expires', 'days_left', 'state'], rows };
}

/** The household access log (empty subject = everyone), newest first. */
export async function audit(api, subject = '') {
  const v = unwrap(await api.get(`${AUDIT}?subject=${encodeURIComponent(String(subject).trim().slice(0, 80))}`)) ?? {};
  const cols = ['at', 'actor', 'subject', 'action', 'kind', 'reason'];
  return { cols, rows: arr(v.rows).map((r) => cols.map((c) => cell(r?.[c]))) };
}

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.status === 403) return 'You do not have access to reports.';
  if (e?.status === 404) return 'That report is not available yet.';
  return 'The report could not be loaded. Try again.';
}
