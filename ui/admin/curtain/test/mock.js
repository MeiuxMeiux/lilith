// Mock curtain admin server (fixture product "Nocturne"), shaped like plugins/curtain
// routes.rs. Requests go through the shell's real admin client (real CSRF header). It
// is a mock: no test here reaches a real site's curtain.
import { client } from '../../shell/src/api.js';

export const NOW = 1_800_000_000_000;
export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const LINKS = [
  { id: 'a1', label: 'Promoter', created_at: NOW - 9e6, expires_at: NOW + 5 * 86400_000, revoked_at: null, last_used_at: null, uses: 2 },
  { id: 'b2', label: '<b>Label</b>', created_at: NOW - 1e6, expires_at: NOW + 3 * 3600_000, revoked_at: null, last_used_at: null, uses: 0 },
];

/** `status` answers the overview GET with that code; `fail` answers POSTs with that code. */
export function server({ on = false, links = LINKS, status = 200, fail = 0 } = {}) {
  const s = { calls: [], on, links: links.map((l) => ({ ...l })) };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body, headers: new Headers(init.headers) });
    if (method === 'GET' && u === '/p/curtain/admin') return status === 200 ? json({ state: { on: s.on, teaser: 'coming-soon' }, links: s.links }) : json({}, status);
    if (method !== 'POST') return json({}, 404);
    if (fail) return json({ error: 'nope' }, fail);
    if (u === '/p/curtain/admin/switch') return ((s.on = body.on), json({ state: { on: s.on, teaser: 'coming-soon' } }));
    if (u === '/p/curtain/admin/links') {
      const link = { id: 'c3', label: body.label, created_at: NOW, expires_at: NOW + body.hours * 3600_000, revoked_at: null, last_used_at: null, uses: 0 };
      s.links.push(link);
      return json({ link, path: '/p/curtain/enter/tok123' });
    }
    const m = /^\/p\/curtain\/admin\/links\/([^/]+)\/revoke$/.exec(u);
    if (m) return json({ revoked: m[1] });
    return json({}, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
