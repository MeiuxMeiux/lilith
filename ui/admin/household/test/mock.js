// Mock household admin server (fixture product "Nocturne"), shaped like the DD-03 contract.
// Requests go through the shell's real admin client (real CSRF header). Medical reads need
// the `medical` perm flag and log every read with its reason.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const ROWS = () => [
  { id: 'g1', guardian: 'Morgan Vale', contacts: 1, pickups: 2, kids: [
    { id: 'k1', name: 'Wren', birth_year: 2017, has_allergy: true, dietary: ['vegan', 'BAD tag!'], has_notes: true },
    { id: 'k2', name: 'Ash <b>x</b>', birth_year: 2019, has_allergy: false, dietary: [], has_notes: false },
  ] },
  { id: 'g2', guardian: 'Rook Lane', contacts: 0, pickups: 0, kids: [{ id: 'k3', name: 'Lark', birth_year: 2016 }] },
  { id: 'bad id!', guardian: 'Junk' },
];

export function server({ rows = ROWS(), status = 200, medical = true, perms = ['household.view'] } = {}) {
  const s = { calls: [], reads: [], season: [] };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, q: Object.fromEntries(u.searchParams), method, body, headers: new Headers(init.headers) });
    if (u.pathname === '/admin/api/nav') return json({ perms });
    if (status !== 200) return json({ error: 'forbidden' }, status);
    const p = u.pathname.replace('/p/household/api/admin', '');
    if (method === 'GET' && p === '/households') {
      const t = (u.searchParams.get('q') || '').toLowerCase();
      return json({ rows: rows.filter((r) => !t || JSON.stringify(r).toLowerCase().includes(t)) });
    }
    const m = /^\/dependents\/([\w-]+)\/medical$/.exec(p);
    if (method === 'POST' && m) {
      if (!medical) return json({ error: 'forbidden' }, 403);
      s.reads.push({ id: m[1], reason: body.reason });
      return json({ notes: 'Peanut allergy; epipen in the front pocket.', logged_at: '2026-12-08T15:00:00Z' });
    }
    if (method === 'PUT' && p === '/settings') {
      if (!perms.some((x) => ['household.manage', 'household.*', '*'].includes(x))) return json({ error: 'forbidden' }, 403);
      return s.season.push(body.season_end_ms), json({ ok: true });
    }
    return json({}, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
