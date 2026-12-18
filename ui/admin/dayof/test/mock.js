// Mock day-of server (fixture product "Nocturne"), shaped like the DD-09 contract in src/api.js.
// Requests go through the shell's real admin client (real CSRF header). `offline` makes fetch
// throw; `lose: n` applies a write then drops its reply n times; a seen key answers 409.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const at = (h, m = 0) => Date.UTC(2027, 0, 10, h, m);
export const RUN = { id: 'r1', title: 'Nocturne early', starts: at(16), ends: at(19), tz: 'America/New_York' };
export const LEGS = (n = 3) => [
  { id: 'l1', label: 'Board', at: at(16), expected: 3, counted: 0 },
  { id: 'l2', label: 'Arrive', at: at(16, 30), expected: 3, counted: 0 },
  { id: 'l3', label: 'Lunch', at: at(17, 30), expected: 3, counted: 0 },
  { id: 'l4', label: 'Leave', at: at(18, 30), expected: 3, counted: 0 },
  { id: 'l5', label: 'Drop-off', at: at(19), expected: 3, counted: 0 },
].slice(0, n);
export const KIDS = () => [
  { id: 'k2', name: 'Wren Vale', paid: 'partial', unmet: ['Waiver'], allergy: ['Peanut'], pickups: [{ id: 'p1', name: 'Morgan Vale', relation: 'Parent' }, { id: 'p2', name: 'Ash Vale', relation: 'Aunt' }], checks: {} },
  { id: 'k1', name: 'Sol Rowe', paid: 'paid', unmet: [], allergy: [], pickups: [{ id: 'p3', name: 'Kit Rowe', relation: 'Parent' }], checks: { l1: 'in' } },
  { id: 'k3', name: 'Ivy Lark', paid: 'credit', unmet: [], allergy: [], pickups: [], checks: {} },
];
export const CODE = '2468013579';

export function server({ role = 'supervisor', legs = 3, runs = [RUN], status = 200, offline = false, lose = 0, bare = false } = {}) {
  const ok = (v) => json(bare ? v : { ok: true, data: v }); // the plugin's read envelope (web_day.rs)
  const s = { calls: [], role, offline, lose, applied: 0, keys: new Set(), misses: 0 };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, q: Object.fromEntries(u.searchParams), method, body, headers: new Headers(init.headers) });
    if (s.offline) throw new TypeError('Failed to fetch');
    if (status !== 200) return json({ error: 'down' }, status);
    const p = u.pathname.replace('/p/runs/api/day', '');
    if (method === 'GET' && p === '/runs') return ok({ runs });
    if (method === 'GET' && p === '/runs/r1/manifest') {
      return ok({ run: RUN, role: s.role, legs: LEGS(legs), kids: KIDS() }); // oversharing on purpose: the UI drops it
    }
    if (method === 'POST' && !p.startsWith('/runs/r1/')) return json({ error: 'not_assigned' }, 403);
    if (method === 'POST' && p === '/runs/r1/checkout') {
      if (body.code !== CODE) return json({ error: 'code' }, ++s.misses > 4 ? 429 : 422);
      return json({ ok: true });
    }
    if (method === 'POST') {
      if (s.keys.has(body.key)) return json({ error: 'duplicate' }, 409);
      s.keys.add(body.key);
      s.applied++;
      if (s.lose > 0) (s.lose--, (() => { throw new TypeError('reply lost'); })());
      return json({ ok: true });
    }
    return json({}, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
