// Mock staff profile server (fixture product "Nocturne"), shaped like the DD-37 contract in
// src/profile_api.js. Requests go through the shell's real admin client (real CSRF header);
// views, changes and file opens land in `log`, like household_access_log server-side.
import { client } from '../../shell/src/api.js';
import { json } from './mock.js';

export const KID = () => ({
  id: 'k1', kind: 'kid', name: 'Wren', guardian: { id: 'g1', name: 'Morgan Vale' }, consent_photo: false,
  tags: ['early pickup', 'BAD TAG!!'], tag_options: ['early pickup', 'sibling', 'needs reminder'],
  notes: [
    { id: 'n1', body: 'Prefers the front seat.', author: 'Ivy', at: '2026-12-01T10:00:00Z', pinned: false },
    { id: 'n2', body: 'Grandparent picks up on Fridays.', author: 'Ivy', at: '2026-11-20T10:00:00Z', pinned: true },
    { id: 'bad id!', body: 'junk' },
  ],
  files: [{ id: 'f1', name: 'pickup-letter.pdf', kind: 'doc', size: 20480, at: '2026-11-21T09:00:00Z', by: 'Ivy' }],
  timeline: [
    { type: 'booking', text: 'Booked Nocturne run, Dec 12', by: 'Morgan Vale', at: '2026-12-02T08:00:00Z' },
    { type: 'payment', text: 'Paid $45 cash', by: 'Ivy', at: '2026-12-03T08:00:00Z' },
    { type: 'incident', text: 'Scraped knee, cleaned and logged', by: 'Ivy', at: '2026-11-15T16:00:00Z' },
    { type: 'nonsense', text: 'dropped' },
  ],
  viewers: [
    { who: 'Ivy', action: 'viewed profile', change: false, what: 'profile', at: '2026-12-04T09:00:00Z' },
    { who: 'Ash', action: 'added note', change: true, what: 'note n1', at: '2026-12-01T10:00:00Z' },
  ],
});

export function profileServer({ data = KID(), status = 200 } = {}) {
  const s = { calls: [], log: [], data };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const form = init.body instanceof FormData ? init.body : null;
    const body = init.body && !form ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, method, body, form, headers: new Headers(init.headers) });
    if (status !== 200) return json({ error: 'nope' }, status);
    const m = /^\/p\/household\/api\/admin\/profiles\/(guardian|kid)\/([\w-]+)(\/.*)?$/.exec(u.pathname);
    if (!m || m[2] !== s.data.id) return json({}, 404);
    const rest = m[3] ?? '';
    const note = /^\/notes\/([\w-]+)$/.exec(rest);
    const opened = /^\/files\/([\w-]+)\/open$/.exec(rest);
    if (method === 'GET' && !rest) return s.log.push('view'), json(s.data);
    if (method === 'POST' && rest === '/notes') {
      const n = { id: 'n9', body: body.body, pinned: body.pinned, author: 'You', at: '2026-12-08T17:00:00Z' };
      return s.log.push('note'), s.data.notes.push(n), json(n);
    }
    if (method === 'PUT' && note) {
      const n = s.data.notes.find((x) => x.id === note[1]);
      return n ? (s.log.push('pin'), (n.pinned = body.pinned), json(n)) : json({}, 404);
    }
    if (method === 'PUT' && rest === '/tags') return s.log.push('tags'), (s.data.tags = body.tags), json({ tags: body.tags });
    if (method === 'POST' && rest === '/files') {
      if (form.get('kind') === 'photo' && !s.data.consent_photo) return json({ error: 'consent' }, 409);
      const f = form.get('file');
      return s.log.push('file'), json({ id: 'f9', name: f.name, kind: form.get('kind'), size: f.size, at: '2026-12-08T17:05:00Z', by: 'You' });
    }
    if (method === 'POST' && opened) return s.log.push(`open ${opened[1]}`), json({ url: `/p/household/files/${opened[1]}?t=short`, logged_at: '2026-12-08T17:06:00Z' });
    return json({}, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
