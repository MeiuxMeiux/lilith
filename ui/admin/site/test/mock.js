// Mock site-settings server (fixture product "Nocturne"), shaped like W4-05b. Requests go
// through the shell's real admin client, so the CSRF header on PUT/POST is real.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const KEY = 'test-key-not-secret';

/** `status` answers the GET; `write` answers PUT/POST with that code. */
export function server({ status = 200, write = 200, key = KEY } = {}) {
  const s = { calls: [], n: 0, v: { security_contact: '', indexnow: false, key: key || null, key_url: key ? `https://nocturne.example/${key}.txt` : null } };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (u === '/admin/api/site/settings' && method === 'GET') return status === 200 ? json(s.v) : json({ error: 'forbidden' }, status);
    if (write !== 200) return json({ error: write === 422 ? 'bad_contact' : 'nope' }, write);
    if (u === '/admin/api/site/settings' && method === 'PUT') {
      s.v = { ...s.v, security_contact: body.security_contact, indexnow: body.indexnow };
      return json(s.v);
    }
    if (u === '/admin/api/site/settings/indexnow/rotate' && method === 'POST') {
      const k = `${String(++s.n).repeat(8)}feedfacefeedfacefeedface`;
      s.v = { ...s.v, key: k, key_url: `https://nocturne.example/${k}.txt` };
      return json(s.v);
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
