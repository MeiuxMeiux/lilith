// Mock W7-05b tickets server (fixture product "Nocturne"). Requests go through the shell's
// real admin client (CSRF header real). Options: perms (nav perms), denied (every tickets
// call 403), race (the next status POST answers 409 after the ticket moved elsewhere),
// extra (more tickets: partial rows over a plain new bug), stuck (ids whose status POST is 409).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/admin/api/tickets';
export const NAV = '/admin/api/nav';
export const XSS = '<script>alert(1)</script><img src=x onerror=alert(2)>';
const MOVES = { new: ['triaged', 'in_progress', 'resolved', 'wontfix'], triaged: ['in_progress', 'resolved', 'wontfix'], in_progress: ['triaged', 'resolved', 'wontfix'], resolved: ['triaged'], wontfix: ['triaged'] };

const base = () => ({
  7: { id: 7, number: 41, title: 'Player stalls at midnight', kind: 'bug', status: 'new', created: 0, body: `Steps:\n1. open radio\n${XSS}`,
    page_url: 'https://nocturne.test/radio?x=1', user_agent: 'Mozilla/5.0 (X11; Linux x86_64) Nocturne/1.0', reporter: 'm***@n***', hidden: false,
    comments: [{ author: 'sam', body: 'Seen it too.', internal: false, at: 0 }, { author: 'ops', body: 'Likely the cache.', internal: true, at: 0 }],
    shots: [{ id: 'a1', w: 1280, h: 720 }, { id: 'a2', w: 640, h: 480 }],
    anchor: { x_pct: 12.5, y_pct: 40, selector: 'main > h2', viewport: '390x844', skin: 'obsidian' } },
  8: { id: 8, number: 42, title: 'Add dark schedule', kind: 'idea', status: 'resolved', created: 0, body: 'Please.', page_url: '', user_agent: '', reporter: 'anonymous', hidden: false, comments: [], shots: [], anchor: null },
});

const plain = (x) => ({ title: `Ticket ${x.id}`, kind: 'bug', status: 'new', created: 0, body: '', page_url: '', user_agent: '', reporter: 'anonymous', hidden: false, comments: [], shots: [], anchor: null, number: x.id, ...x });

export function server({ perms = ['tickets.view', 'tickets.triage'], denied = false, race = false, extra = [], stuck = [] } = {}) {
  const s = { calls: [], db: base(), race };
  for (const x of extra) s.db[x.id] = plain(x);
  const row = (t) => ({ id: t.id, number: t.number, title: t.title, kind: t.kind, status: t.status, created: t.created, comments: t.comments.length, shots: t.shots.length });
  const detail = (t) => {
    const { comments, shots, anchor, roadmap = null, ...ticket } = t;
    return { ticket, comments, shots, anchor, roadmap };
  };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (u === NAV) return json({ entries: [], perms });
    if (!u.startsWith(B)) return json({ error: 'not_found' }, 404);
    if (denied) return json({ error: 'forbidden' }, 403);
    const [path, qs = ''] = u.split('?');
    if (path === B && method === 'GET') {
      const p = new URLSearchParams(qs);
      const ok = (t) => (!p.get('status') || t.status === p.get('status')) && (!p.get('kind') || t.kind === p.get('kind')) && (!p.get('q') || t.title.toLowerCase().includes(p.get('q').toLowerCase()));
      return json(Object.values(s.db).filter(ok).map(row));
    }
    const m = /^\/admin\/api\/tickets\/(\d+)(?:\/(status|comments|hide|roadmap))?$/.exec(path);
    const t = m && s.db[m[1]];
    if (!t) return json({ error: 'not_found' }, 404);
    const tail = m[2];
    if (method === 'GET' && !tail) return json(detail(t));
    if (method !== 'POST') return json({ error: 'method' }, 405);
    if (tail === 'status') {
      if (s.race) (s.race = false), (t.status = 'resolved');
      if (stuck.includes(t.id)) return json({ error: 'bad_transition', from: t.status, to: body.to }, 409);
      if (!MOVES[t.status].includes(body.to)) return json({ error: 'bad_transition', from: t.status, to: body.to }, 409);
      return (t.status = body.to), json(detail(t));
    }
    if (tail === 'roadmap') {
      if (t.kind !== 'idea') return json({ error: 'not_idea' }, 409);
      t.roadmap ??= { item: `rm-${t.id}`, status: 'later', public: false, votes: 0, created: true };
      return json(t.roadmap);
    }
    if (tail === 'comments') return t.comments.push({ author: 'you', body: body.body, internal: body.internal, at: 0 }), json({}, 201);
    return (t.status = 'wontfix'), (t.hidden = true), json(detail(t));
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  /** The calls as `METHOD url` lines, for exact-list assertions. */
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}
