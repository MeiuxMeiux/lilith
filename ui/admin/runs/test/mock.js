// Mock runs admin server (fixture product "Nocturne"): the plugin's real routes and shapes,
// every answer { ok: true, data } like web.rs `val` (errors { ok: false, error }). Routes the
// plugin lacks (test/routes.js MISSING) keep the view contract, still enveloped. Requests go
// through the shell's real admin client (real CSRF header). Board routes (a trip's Bookings)
// go to board_mock.js; apply false never writes.
import { client } from '../../shell/src/api.js';
import { boardServer } from './board_mock.js';
import { pricesServer } from './prices_mock.js';
import { stopsServer } from './stops_mock.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
/** A served answer, enveloped like the plugin. */
export const ok = (v) => json({ ok: true, data: v });
const at = (d, h) => Date.UTC(2027, 0, d, h);
export const RUNS = () => [
  { id: 'r2', title: 'Nocturne late', template: 't1', starts: at(10, 21), ends: at(11, 1), tz: 'America/New_York', seats: 10, held: 1, booked: 3, open: false, price: { list: 12000, promo: null } },
  { id: 'r1', title: 'Nocturne early', template: 't1', starts: at(10, 16), ends: at(10, 20), tz: 'America/New_York', seats: 10, held: 2, booked: 2, open: true, price: { list: 12000, promo: { name: 'launch special', price: 10000 } } },
  { id: 'bad id!' },
];
export const TEMPLATES = () => [{ id: 't1', title: 'Nocturne Sunday', days: [0], start: '11:00', minutes: 240, from: '2027-01-03', to: '2027-01-31', skips: ['2027-01-17'], seats: 10, list: 12000, on: false }];
/** runs_config as stored (config.rs answers hold_ms/offer_ms from the minutes/hours keys). */
export const CFG = { booking_enabled: false, seats: 10, list_cents: 12000, hold_minutes: 15, offer_hours: 12, block_minutes: 240, sibling_on: true, sibling_pct: 10, policy_version: 1, operator_refund_pct: 100 };
const AFFECTED = [{ booking: 'b1', guardian: 'Morgan Vale', kids: ['Wren', 'Ash'] }, { booking: 'b2', guardian: 'Kit Rowe', kids: ['Sol'] }];

export function server({ status = 200, stepped = false, users = true } = {}) {
  const s = { calls: [], steppedUp: stepped, runs: RUNS(), templates: TEMPLATES(), cfg: { ...CFG } };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, q: Object.fromEntries(u.searchParams), method, body, headers: new Headers(init.headers) });
    if (status !== 200) return json({ ok: false, error: 'forbidden' }, status);
    const p = u.pathname.replace('/p/runs/api/admin', '');
    if (method === 'GET' && p === '/runs') return ok({ runs: s.runs });
    if (method === 'GET' && p === '/templates') return ok({ templates: s.templates });
    if (method === 'GET' && p === '/config') return ok({ ...s.cfg, hold_ms: s.cfg.hold_minutes * 60000, offer_ms: s.cfg.offer_hours * 3600000 });
    const c = /^\/config\/([a-z_]+)$/.exec(p);
    if (method === 'PUT' && c) return /^(true|false|\d+)$/.test(body?.value) ? ((s.cfg[c[1]] = /^\d+$/.test(body.value) ? Number(body.value) : body.value === 'true'), ok(null)) : json({ ok: false, error: 'invalid' }, 422);
    let m = /^\/runs\/(r\d)$/.exec(p);
    if (method === 'PUT' && m && s.fail?.includes(m[1])) return json({ ok: false, error: 'conflict' }, 409);
    if (method === 'PUT' && m) {
      const r = s.runs.find((x) => x.id === m[1]);
      Object.assign(r, 'open' in body ? { open: body.open } : { seats: body.seats, price: { list: body.list_cents ?? 12000, promo: null } });
      return ok({ id: r.id, template: 't1', day: '2027-01-10', starts_ms: r.starts, ends_ms: r.ends, tz: r.tz, seats: r.seats, list_cents: body.list_cents ?? null, open: r.open, cancelled: false });
    }
    const report = (n) => ok({ runs: Array.from({ length: n }, (_, i) => [`r${i + 1}`, 0, 0]), seats: 3, guardians: n === 1 ? ['g1', 'g2'] : ['g1'] });
    if (method === 'POST' && /^\/runs\/r\d\/move$/.test(p)) return report(1);
    if (method === 'POST' && p === '/templates/t1/bulk') return report(3);
    if (method === 'POST' && p === '/templates') return ok('t9');
    if (method === 'POST' && p === '/templates/t9/generate') return ok(['r5', 'r6', 'r7', 'r8']);
    if (method === 'PUT' && p === '/templates/t1') return ok({ id: 't1', runs: 4 });
    const st = (s.stops ??= stopsServer({ users })).fetch(p, u, method, body);
    if (st) return st;
    const pr = (s.prices ??= pricesServer()).fetch(p, method, body);
    if (pr) return pr;
    if (/^\/(runs\/r1\/board|seats\/|checks|policy)/.test(p)) return (s.board ??= boardServer()).fetch(url, init);
    return json({ ok: false, error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
