// Mock reports server (fixture product "Nocturne"), shaped like the runs plugin's
// /p/runs/api/admin/reports routes, the crew roster and the household access log.
import { client } from '../../shell/src/api.js';

export const NOW = '2026-12-08';
export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const T = (cols, rows) => ({ ok: true, data: { cols, rows } });
const at = (d, h) => Date.UTC(2026, 11, d, h);
/** Admin runs route rows: one past, one cancelled, six ahead (one full). */
export const TRIPS = () => [
  ['n0', 7, 10, 2, false], ['n1', 13, 10, 4, false], ['nx', 9, 10, 0, true], ['n2', 20, 8, 8, false],
  ['n3', 27, 10, 0, false], ['n4', 28, 10, 1, false], ['n5', 29, 10, 2, false], ['n6', 30, 10, 3, false],
].map(([id, d, seats, booked, cancelled]) => ({ id, title: `Nocturne ${id}`, starts: at(d, 21), ends: at(d, 23), tz: 'America/New_York', seats, held: 0, booked, cancelled }));
export const FIX = () => ({
  runs: T(['run', 'day', 'cancelled', 'held', 'pending', 'confirmed', 'cancelled_seats', 'rain_checked', 'waiting', 'booked_cents', 'paid_cents'], [['n1', '2026-12-13', 0, 1, 1, 3, 0, 0, 2, 40000, 24000]]),
  revenue: T(['method', 'payments', 'cents'], [['cash', 2, 8000], ['refunded', 1, -5000], ['stripe', 3, 30000]]),
  paid: T(['paid', 'method', 'seats', 'paid_cents'], [['partial', 'cash', 1, 4000], ['unpaid', '', 2, 0]]),
  balances: T(['seat', 'run', 'day', 'dependent', 'guardian', 'state', 'due_cents'], [['s1', 'n1', '2026-12-13', '=HYPERLINK(1)', 'g1', 'confirmed', 6000]]),
  checks: T(['seat', 'run', 'day', 'dependent', 'guardian', 'missing'], []),
  waivers: T(['run', 'day', 'seats', 'waiver_ok', 'missing'], [['n1', '2026-12-13', 4, 3, 1]]),
  waitlist: T(['run', 'day', 'waiting', 'offered', 'taken', 'expired', 'left'], [['n1', '2026-12-13', 2, 0, 0, 0, 0]]),
  noshows: T(['seat', 'run', 'day', 'dependent', 'guardian', 'marked_by', 'at_ms'], []),
  credits: T(['line', 'credits', 'cents'], [['issued', 2, 20000], ['used', 1, 10000], ['expiring_30d', 1, 10000]]),
  roster: {
    kinds: [{ kind: 'cpr', label: 'CPR / first aid' }],
    members: [
      { id: 'm1', name: 'Bo Reed', tier: 'adult', certs: [{ kind: 'cpr', expires: '2026-12-20' }, { kind: 'bg', expires: '2027-09-01' }] },
      { id: 'm3', name: 'Ash Vale', tier: 'junior', certs: [{ kind: 'cpr', expires: '2026-12-01' }] },
    ],
  },
  trips: TRIPS(),
  access: { rows: [{ at: '2026-12-08T10:00:00Z', actor: 'staff1', subject: 'kid:k1', action: 'view', kind: 'profile', reason: '+1 call' }] },
});

export function server({ data = FIX(), status = 200 } = {}) {
  const s = { calls: [], data };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    s.calls.push({ path: u.pathname, search: u.search, method: init.method ?? 'GET' });
    if (status !== 200) return json({ ok: false, error: 'nope' }, status);
    if (u.pathname === '/p/crew/api/roster') return json(s.data.roster);
    if (u.pathname === '/p/household/api/admin/access') return json(s.data.access);
    if (u.pathname === '/p/runs/api/admin/runs') return json({ ok: true, data: { runs: s.data.trips } });
    const m = /^\/p\/runs\/api\/admin\/reports\/([a-z]+)$/.exec(u.pathname);
    return m && s.data[m[1]] ? json(s.data[m[1]]) : json({ ok: false, error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
