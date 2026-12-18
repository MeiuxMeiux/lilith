// Mock role-matrix server (fixture product "Nocturne"), shaped like W3-05c. Requests go
// through the shell's real admin client, so the CSRF header on writes is real.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const PERMS = ['content.edit', 'content.view', 'support.view'];
const ROLES = () => [
  { name: 'writer', builtin: false, perms: ['content.view'] },
  { name: 'owner', builtin: true, perms: [...PERMS] },
  { name: 'editor', builtin: true, perms: ['content.edit', 'content.view'] },
];

/** `status` answers the GET with that code; `write` answers writes with that code. */
export function server({ status = 200, write = 200, audit = 200 } = {}) {
  const s = { calls: [], roles: ROLES() };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body: init.body });
    if (method === 'GET' && u === '/admin/api/roles') return status === 200 ? json({ perms: PERMS, roles: s.roles }) : json({ error: 'forbidden' }, status);
    if (method === 'GET' && u.startsWith('/admin/api/audit')) return audit === 200 ? json(auditPage(new URL(u, 'http://x').searchParams)) : json({ error: 'forbidden' }, audit);
    if (write !== 200) return json({ error: 'nope' }, write);
    if (method === 'POST' && u === '/admin/api/roles') {
      const b = JSON.parse(init.body);
      const src = s.roles.find((r) => r.name === b.from);
      s.roles.push({ name: b.name, builtin: false, perms: [...src.perms] });
      return json({ name: b.name }, 201);
    }
    const m = /^\/admin\/api\/roles\/([^/]+)\/perms\/([^/]+)$/.exec(u);
    if (m && (method === 'PUT' || method === 'DELETE')) {
      const r = s.roles.find((x) => x.name === decodeURIComponent(m[1]));
      const p = decodeURIComponent(m[2]);
      r.perms = r.perms.filter((x) => x !== p);
      if (method === 'PUT') r.perms.push(p);
      return json({ ok: true, held: method === 'PUT' });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}

// Activity log: 60 rows, newest first, 50 a page by a `before` seq cursor.
const OWNER = '01JNOCTURNEOWNER0000000000';
const ROW = (seq) => ({ seq, ts: Date.UTC(2026, 11, 1) + seq * 60_000, who: OWNER, name: 'Nocturne Owner',
  action: seq % 2 ? 'rbac.RoleChanged' : 'waivers.publish', words: seq % 2 ? "changed someone's role" : 'published a waiver',
  target: seq === 60 ? '=cmd' : `t${seq}`, detail: seq % 2 ? { from: 'editor', to: 'admin' } : { version: seq } });
function auditPage(q) {
  const before = Number(q.get('before') ?? 61), act = q.get('action') ?? '';
  const all = Array.from({ length: 60 }, (_, i) => ROW(60 - i)).filter((r) => r.seq < before && r.action.startsWith(act));
  const rows = all.slice(0, 50);
  return { rows, next: all.length > 50 ? rows.at(-1).seq : null, people: [{ id: OWNER, name: 'Nocturne Owner' }], chain: { intact: true, rows: 60 } };
}
