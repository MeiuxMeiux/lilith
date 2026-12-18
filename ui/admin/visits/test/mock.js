// Mock visits server (fixture product "Nocturne"), shaped like plugins/visits routes.
// Requests go through the shell's real admin client (real CSRF header). Forget answers
// 403 step_up until a step-up succeeds; `owner: false` answers 403 forbidden instead.
import { client } from '../../shell/src/api.js';
import FIX from './fixture.json';

export { FIX };
export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const EMPTY = { summary: { days: [], total: 0, uniques: 0, anonymous: 0 }, pages: { rows: [] }, referrers: { rows: [] }, devices: { rows: [] } };

/** `data` answers the four GETs; `status` fails them; `stepped` starts stepped up. */
export function server({ data = FIX, status = 200, stepped = false, owner = true } = {}) {
  const s = { calls: [], steppedUp: stepped, forgot: [] };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    s.calls.push({ url: String(url), path: u.pathname, q: Object.fromEntries(u.searchParams), method, headers: new Headers(init.headers) });
    const m = /^\/p\/visits\/api\/(summary|pages|referrers|devices|forget)$/.exec(u.pathname);
    if (!m) return json({}, 404);
    if (method === 'GET') return status === 200 ? json(data[m[1]]) : json({ error: 'forbidden' }, status);
    if (m[1] !== 'forget') return json({}, 405);
    if (!owner) return json({ ok: false, error: 'forbidden' }, 403);
    if (!s.steppedUp) return json({ ok: false, error: 'step_up' }, 403);
    s.forgot.push(u.searchParams.get('before'));
    return json({ ok: true, deleted: 3 });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
