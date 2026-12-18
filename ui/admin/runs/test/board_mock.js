// Mock board + policy server (fixture "Nocturne" runs): the plugin's real board routes and
// shapes, every answer { ok: true, data } (web.rs `val`). Check flips and bulk sets write
// who/when; a rain check (not its preview) and publish answer 403 step_up until stepped up. Policy routes are not served yet (test/routes.js MISSING); same envelope.
import { client } from '../../shell/src/api.js';
import { json, ok as data } from './mock.js';

export const CHECKS = () => [
  { id: 'waiver', label: 'Our waiver', required: true, on: true },
  { id: 'member', label: 'Membership confirmed', required: true, on: true },
  { id: 'contact', label: 'Emergency contact', required: false, on: true },
  { id: 'old', label: 'Retired check', required: false, on: false },
];
const ok = (by = 'Dee Staff') => ({ ok: true, by, at: Date.UTC(2027, 0, 5, 15) });
export const ROWS = () => [
  { seat: 's1', kid: 'Wren', guardian: 'Morgan Vale', state: 'pending_checks', paid: { state: 'unpaid', method: '', cents: 0, total: 10000 }, checks: { waiver: ok() } },
  { seat: 's2', kid: 'Ash', guardian: 'Morgan Vale', state: 'pending_checks', paid: { state: 'partial', method: 'cash', cents: 5000, total: 10000 }, checks: {} },
  { seat: 's3', kid: 'Sol', guardian: 'Kit Rowe', state: 'confirmed', paid: { state: 'paid', method: 'card', cents: 10000, total: 10000 }, checks: { waiver: ok(), member: ok(), contact: ok() } },
  { seat: 's4', kid: '=HYPERLINK("x")', guardian: 'Pat, "Quote" Lee', state: 'held', paid: { state: 'credit', method: 'credit', cents: 10000, total: 10000 }, checks: {} },
  { seat: 'bad seat!' },
];
const POLICY = () => ({ rules: { cutoff_hours: 48, early: 'refund_or_credit', late: 'credit', no_show: 'none', credit_months: 12 }, text: 'Cancel 48 hours ahead for a refund or credit.', version: 1, published: false, versions: [{ version: 1, at: Date.UTC(2027, 0, 2), by: 'Dee Staff', published: false }] });

export function boardServer({ status = 200, stepped = false, named = false } = {}) {
  const s = { calls: [], named, steppedUp: stepped, rows: named ? [...ROWS(), { seat: 's5', kid: 'k9', guardian: 'g9', state: 'held', paid: { state: 'unpaid', cents: 0, total: 10000 }, checks: {} }] : ROWS(), checks: CHECKS(), policy: POLICY(), rained: 0, cancelled: false, next: [{ id: 'r7', title: 'Nocturne late', starts: Date.UTC(2027, 0, 17, 16), tz: 'America/New_York' }] };
  const find = (id) => s.rows.find((r) => r.seat === id);
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, method, body, headers: new Headers(init.headers) });
    if (status !== 200) return json({ ok: false, error: 'forbidden' }, status);
    const p = u.pathname.replace('/p/runs/api/admin', '');
    if (method === 'GET' && p === '/runs/r1/board') return data({ run: { id: 'r1', title: 'Nocturne early', starts: Date.UTC(2027, 0, 10, 16), tz: 'America/New_York', cancelled: s.cancelled }, checks: s.checks, rows: s.rows });
    let m = /^\/seats\/(s\d)\/checks\/(\w+)$/.exec(p);
    if (method === 'POST' && m) { const r = find(m[1]); r.checks = { ...r.checks, [m[2]]: body.ok ? ok('You') : { ok: false } }; return data(r); }
    if (method === 'POST' && p === '/runs/r1/board/bulk') { for (const id of body.seats) { const r = find(id); r.checks = { ...r.checks, [body.check]: body.ok ? ok('You') : { ok: false } }; } return data({ rows: s.rows, failed: [] }); }
    m = /^\/seats\/(s\d)\/(paid|override)$/.exec(p);
    if (method === 'POST' && m) {
      const r = find(m[1]);
      if (m[2] === 'paid') r.paid = { state: r.paid.cents + body.amount >= r.paid.total ? 'paid' : 'partial', method: body.method, cents: r.paid.cents + body.amount, total: r.paid.total };
      else { r.override = { reason: body.reason, by: 'You', at: Date.UTC(2027, 0, 6) }; r.state = 'confirmed'; }
      return data(r);
    }
    if (method === 'GET' && u.pathname === '/p/household/api/admin/households') return s.named ? json({ rows: [{ id: 'g9', guardian: 'Robin Ames', kids: [{ id: 'k9', name: 'Juniper' }] }] }) : json({ ok: false, error: 'forbidden' }, 403);
    if (method === 'GET' && p === '/checks') return data({ checks: s.checks });
    if (method === 'PUT' && p === '/checks') { s.checks = body.checks.map((c, i) => ({ ...c, id: c.id || `c${i}` })); return data({ checks: s.checks }); }
    if (method === 'POST' && p === '/runs/r1/rain-check') {
      const hit = s.rows.filter((r) => r.state), out = { seats: hit.length, guardians: new Set(hit.map((r) => r.guardian)).size, credit_cents: hit.reduce((t, r) => t + r.paid.cents, 0), refund_cents: 0, notified: 0, next: s.next };
      if (body?.preview) return data(out);
      if (!s.steppedUp) return json({ ok: false, error: 'step_up' }, 403);
      if (!s.cancelled) s.rained++;
      s.cancelled = true;
      return data({ ...out, notified: body?.notify ? out.guardians : 0 });
    }
    if (method === 'GET' && p === '/policy') return data(s.policy);
    if (method === 'PUT' && p === '/policy') { const v = s.policy.version + 1; s.policy = { ...body, version: v, published: false, versions: [...s.policy.versions, { version: v, at: Date.UTC(2027, 0, 6), by: 'You' }] }; return data(s.policy); }
    if (method === 'POST' && p === '/policy/publish') {
      if (!s.steppedUp) return json({ ok: false, error: 'step_up' }, 403);
      s.policy = { ...s.policy, published: true, versions: s.policy.versions.map((x) => ({ ...x, published: x.version === body.version })) };
      return data(s.policy);
    }
    return json({ ok: false, error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
