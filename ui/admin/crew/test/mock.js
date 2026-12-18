// Mock crew server (fixture product "Nocturne"), shaped like DD-10's /p/crew/api routes.
// Requests go through the shell's real admin client (real CSRF header). Assigning a member
// whose cert ends on or before the run day answers 409 not_assignable, like the plugin.
import { client } from '../../shell/src/api.js';
import { blocker } from '../src/certs.js';
import { edits } from './mock_edit.js';

export const NOW = '2026-12-08';
export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const FIX = () => ({
  roster: {
    tiers: { junior: 'Junior crew' },
    kinds: [{ kind: 'background', label: 'Background check' }, { kind: 'cpr', label: 'CPR / first aid' }, { kind: 'Bad!' }],
    members: [
      { id: 'm2', name: 'Cy Moss', tier: 'junior', phone: '', certs: [] },
      { id: 'm1', name: 'Bo Reed', tier: 'adult', phone: '555-0101', certs: [{ id: 'c1', kind: 'cpr', expires: '2026-12-20' }, { id: 'c2', kind: 'background', expires: '2027-09-01' }] },
      { id: 'm3', name: 'Ash Vale', tier: 'adult', phone: '555-0102', certs: [{ id: 'c3', kind: 'cpr', expires: '2026-12-01' }] },
      { id: 'bad id', name: 'Junk' },
    ],
  },
  runs: {
    runs: [
      { id: 'n2', title: 'Nocturne run 2', day: '2026-12-27', min_adults: 2, crew: [] },
      { id: 'n1', title: 'Nocturne run 1', day: '2026-12-13', min_adults: 2, crew: [{ member: 'm1', role: 'lead' }] },
    ],
  },
});

export function server({ data = FIX(), status = 200 } = {}) {
  const s = { calls: [], data };
  const mem = (id) => s.data.roster.members.find((m) => m.id === id);
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, method, body, headers: new Headers(init.headers) });
    if (status !== 200) return json({ error: 'nope' }, status);
    const p = u.pathname.replace('/p/crew/api', '');
    if (method === 'GET' && (p === '/roster' || p === '/runs')) return json(s.data[p.slice(1)]);
    if (method === 'POST' && p === '/members') {
      const m = { id: `m${s.data.roster.members.length + 1}`, ...body, certs: [] };
      s.data.roster.members.push(m);
      return json(m);
    }
    const hit = edits(s, method, p, body);
    if (hit) return hit;
    let m = /^\/members\/([^/]+)\/certs$/.exec(p);
    if (method === 'POST' && m) {
      const c = { id: `c${Date.now()}`, ...body };
      mem(m[1]).certs.push(c);
      return json(c);
    }
    m = /^\/runs\/([^/]+)\/crew(?:\/([^/]+))?$/.exec(p);
    const r = m && s.data.runs.runs.find((x) => x.id === m[1]);
    if (!r) return json({}, 404);
    if (method === 'POST') {
      const b = blocker({ certs: mem(body.member).certs }, r.day);
      if (b) return json({ error: 'not_assignable', why: `${b.kind} expires before ${r.title}.` }, 409);
      r.crew.push({ member: body.member, role: body.role });
      return json({ crew: r.crew });
    }
    r.crew = r.crew.filter((a) => a.member !== m[2]);
    return json({ crew: r.crew, overbooked: 3 });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
