// Mock community moderation server (fixture product "Nocturne"), shaped like W4-04d. Requests
// go through the shell's real admin client, so the CSRF header on POST/PUT is real.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const none = (status) => new Response(null, { status });
export const ITEMS = [
  { comment: 'c1', node: 'post-nocturne-1', author: 'm-ash', held: true, open_flags: 0, reasons: [], excerpt: 'First   night\nat Nocturne.' },
  { comment: 'c2', node: 'post-nocturne-2', author: 'm-ivy', held: false, open_flags: 2, reasons: ['abuse', 'spam'], excerpt: '<img src=x onerror=alert(1)><b>bold</b>' },
];

/** `queue` answers GET queue; `write` answers POST/PUT; `perms` feed GET nav; `rules` GET rules. */
export function server({ queue = 200, write = 204, perms = ['community.moderate'], rules = 200, items = ITEMS } = {}) {
  const s = { calls: [], items: items.map((i) => ({ ...i })), rules: { new_days: 3, links: true, max_mentions: 5 } };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (method === 'GET') {
      if (u === '/admin/api/nav') return json({ perms, spaces: [], panels: [] });
      if (u === '/p/community/mod/queue') return queue === 200 ? json({ items: s.items }) : json({ error: 'nope' }, queue);
      if (u === '/p/community/mod/rules') return rules === 200 ? json(s.rules) : none(rules);
      return none(404);
    }
    if (write !== 204) return write === 422 ? json({ error: 'reason required' }, 422) : none(write);
    if (u === '/p/community/mod/rules' && method === 'PUT') return ((s.rules = body), none(204));
    if (/^\/p\/community\/mod\/(comments|members)\/[^/]+\/(approve|hide|ban|unban|shadow|unshadow)$/.test(u)) return none(204);
    return none(404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.writes = () => s.calls.filter((c) => c.method !== 'GET');
  return s;
}
