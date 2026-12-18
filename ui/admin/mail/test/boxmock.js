// Mock mailboxes server (fixture product "Nocturne") on the boxes contract in
// src/boxes.js, behind the shell's real admin client. 40 threads for address 1 page in
// two pages of 25 + 15; replies and new mail to anyone off the allowlist come back held.
import { client } from '../../shell/src/api.js';
import { json } from './mock.js';
import fx from './fixtures/boxes.json';

const B = '/p/mail/admin/boxes';
const ALLOW = ['desk@nocturne.test'];
const row = (i) => ({ id: 101 + i, address_id: i % 4 === 3 ? 2 : 1, subject: i ? `Thread ${i}` : fx.thread.subject, counterpart: `g${i}***@v***`, state: 'open', unread: i < 2 ? 1 : 0, count: 1 + (i % 3), last_ms: 1764900000000 - i * 60000 });

export function boxServer({ routes = true } = {}) {
  const s = { calls: [], addresses: structuredClone(fx.addresses), sent: [] };
  const all = Array.from({ length: 40 }, (_, i) => row(i));
  const held = (to) => !ALLOW.includes(to);
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://x');
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: String(url), method, body });
    const p = u.pathname;
    if (p === '/p/mail/admin/outbox') return json({ items: [] });
    if (!routes || !p.startsWith(B)) return json({ error: 'not_found' }, 404);
    if (p === `${B}/addresses` && method === 'GET') return json(s.addresses);
    if (p === `${B}/addresses` && method === 'POST') {
      const id = s.addresses.items.length + 1;
      s.addresses.items.push({ id, local_part: body.local_part, display_name: body.display_name, mode: body.mode, signature: '', catch_all: false, unread: 0, forwards: [] });
      return json({ id });
    }
    let m = /^\/p\/mail\/admin\/boxes\/addresses\/(\d+)(\/forwards)?$/.exec(p);
    if (m && method === 'POST') {
      const a = s.addresses.items.find((x) => x.id === Number(m[1]));
      if (!m[2]) return Object.assign(a, body), json({ id: a.id });
      const f = { id: 50 + a.forwards.length, target: body.target, verified: false };
      a.forwards.push(f);
      return json({ id: f.id, verified: false });
    }
    if (p === `${B}/threads` && method === 'GET') {
      const want = Number(u.searchParams.get('address') ?? 0);
      const before = Number(u.searchParams.get('before') ?? 0);
      const pool = all.filter((t) => (!want || t.address_id === want) && (!before || t.id > before));
      const page = pool.slice(0, 25);
      return json({ items: page, next_before: pool.length > 25 ? page.at(-1).id : null });
    }
    m = /^\/p\/mail\/admin\/boxes\/threads\/(\d+)(\/reply)?$/.exec(p);
    if (m && method === 'GET') return json({ ...fx.thread, id: Number(m[1]) });
    if (m && method === 'POST') return s.sent.push(body), json({ id: 902, status: 'held', reason: 'not on the test allowlist' });
    if (p === `${B}/compose` && method === 'POST') {
      s.sent.push(body);
      return json({ id: 903, status: held(body.to) ? 'held' : 'queued', reason: held(body.to) ? 'not on the test allowlist' : null });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne', stepUp: async () => true });
  return s;
}
