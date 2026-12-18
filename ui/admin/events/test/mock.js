// Mock events admin server (fixture product "Nocturne"). Requests go through the shell's
// real admin client (CSRF header real). `refuse`: the next POST answers 400 {error} (or
// 403 for 'denied'); `denied`: every call is 403; `noManage`: venue POSTs are 403;
// `extra`: more stored events; `s.failAt = n`: the n-th create answers 400 times.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/p/events/admin';
const DAY = 864e5;
export const NOW = Date.now();
export const VAULT = { id: 'v1', name: 'The Vault', city: 'Leeds', address: '', url: '' };
const row = (o) => ({ ticket_url: '', flyer_media_id: '', notes_private: '', city: '', venue_id: null, ends_at: null, updated_at: 1, ...o });
export const SOON = row({ id: 'e1', title: 'Nocturne Fridays', kind: 'residency', starts_at: NOW + 3 * DAY, tz: 'Europe/London', venue_id: 'v1', status: 'announced', public: true });
export const DRAFT = row({ id: 'e2', title: 'Nocturne Warehouse', kind: 'gig', starts_at: NOW + 9 * DAY, tz: 'Europe/London', city: 'Leeds', status: 'draft', public: false });
export const OLD = row({ id: 'e3', title: 'Nocturne Radio', kind: 'radio', starts_at: NOW - 30 * DAY, tz: 'UTC', status: 'past', public: true });

export function server({ refuse = '', denied = false, noManage = false, extra = [] } = {}) {
  const s = { calls: [], events: [SOON, DRAFT, OLD, ...extra], venues: [VAULT], refuse, n: 0 };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (denied) return json({ error: 'forbidden' }, 403);
    if (method === 'POST' && s.refuse) {
      const r = s.refuse;
      s.refuse = '';
      return r === 'denied' ? json({ error: 'forbidden' }, 403) : json({ error: r }, 400);
    }
    if (u === `${B}/events` && method === 'GET') return json({ events: s.events });
    if (u === `${B}/venues` && method === 'GET') return json({ venues: s.venues });
    if (u === `${B}/events` && method === 'POST') {
      if (s.failAt && s.n + 1 === s.failAt) return (s.n++, json({ error: 'times' }, 400));
      const id = `new${++s.n}`;
      s.events = [...s.events, { ...body, id, updated_at: 2 }];
      return json({ id });
    }
    if (u === `${B}/venues` && method === 'POST') {
      if (noManage) return json({ error: 'forbidden' }, 403);
      const id = `v${s.venues.length + 1}`;
      s.venues = [...s.venues, { ...body, id }];
      return json({ id });
    }
    const vm = /^\/p\/events\/admin\/venues\/([^/]+)$/.exec(u);
    if (vm && method === 'POST') {
      if (noManage) return json({ error: 'forbidden' }, 403);
      if (!s.venues.some((v) => v.id === vm[1])) return json({ error: 'not_found' }, 404);
      s.venues = s.venues.map((v) => (v.id === vm[1] ? { ...body, id: vm[1] } : v));
      return json({ id: vm[1] });
    }
    const m = /^\/p\/events\/admin\/events\/([^/]+)$/.exec(u);
    if (m && method === 'POST') {
      if (!s.events.some((e) => e.id === m[1])) return json({ error: 'not_found' }, 404);
      s.events = s.events.map((e) => (e.id === m[1] ? { ...body, id: m[1] } : e));
      return json({ id: m[1] });
    }
    if (u === '/p/media/items') return json({ items: [] });
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  /** The last write body sent to `url`. */
  s.last = (url) => [...s.calls].reverse().find((c) => c.method === 'POST' && c.url === url)?.body;
  return s;
}
