// Mock held-inbox server (fixture product "Nocturne"), shaped like W3-06b. Requests go
// through the shell's real admin client, so the CSRF header on POST is real.
import { client } from '../../shell/src/api.js';

export const NOW = 1_800_000_000_000;
export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const ROWS = [
  { id: '01B', route: '/p/mail/lists/subscribe', verdict: 'spam', score: 7, reason: 'link_heavy', held_ms: NOW - 3 * 3600_000, fields: { email: 'night@nocturne.test', list: 'news' } },
  { id: '01A', route: '/p/mail/lists/subscribe', verdict: 'spam', score: 9, reason: 'too_fast', held_ms: NOW - 2 * 86400_000, fields: { email: '<img src=x onerror=alert(1)>', note: '<b>bold</b> & <script>x()</script>' } },
];

/** `status` answers the list GET with that code; `decision` answers POSTs with that code. */
export function server({ rows = ROWS, status = 200, decision = 200 } = {}) {
  const s = { calls: [], open: rows.map((r) => ({ ...r })) };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    s.calls.push({ url: u, method, headers: new Headers(init.headers) });
    if (method === 'GET' && u === '/admin/api/held') return status === 200 ? json({ held: s.open }) : json({ error: 'forbidden' }, status);
    const m = /^\/admin\/api\/held\/([^/]+)\/(release|discard-mark)$/.exec(u);
    if (m && method === 'POST') {
      if (decision !== 200) return json({ error: 'nope' }, decision);
      s.open = s.open.filter((r) => r.id !== m[1]);
      return json({ ok: true, decision: m[2] === 'release' ? 'released' : 'discarded' });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
