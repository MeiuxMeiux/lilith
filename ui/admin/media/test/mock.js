// Mock media server (fixture product "Nocturne"): requests go through the shell's real
// admin client (CSRF header real). Upload answers ids m1, m2, ... and keeps the query meta;
// meta POST stores (422 refused for generated + person, like policy.rs); `denied` = every
// call 403; `refuse` = next upload answers {status, error}; `uploadOnly` = meta + retire 403.
// Retire: 409 {pages} while a published use exists (pages = owners), restore clears it.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(v === null ? null : JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const META = { alt: '', credit: '', licence: '', source_url: '', consent: 'owner_supplied', has_person: false, focal_x: 0.5, focal_y: 0.5 };
export const MOON = { id: 'm0', kind: 'image', mime: 'image/webp', bytes: 48000, width: 1600, height: 900, colour: '#223344', created_at: 1, meta: { ...META, alt: 'A full moon', licence: 'owned' } };

export function server({ denied = false, refuse = null, seed = [MOON], uploadOnly = false } = {}) {
  const s = { calls: [], items: structuredClone(seed), n: 0, uses: {} };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://x');
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' ? JSON.parse(init.body) : init.body ?? null;
    s.calls.push({ path: u.pathname, query: u.searchParams, method, headers: new Headers(init.headers), body });
    if (denied) return json({ error: 'forbidden' }, 403);
    if (u.pathname === '/p/media/items') return json({ items: s.items.filter((i) => !i.retired) });
    const inUse = (id) => (s.uses[id] ?? []).filter((x) => x.published).map((x) => x.owner);
    const off = (it) => (inUse(it.id).length ? 'in_use' : ((it.retired = true), 'ok'));
    if (u.pathname.startsWith('/p/media/retire') && uploadOnly) return json({ error: 'forbidden' }, 403);
    if (u.pathname === '/p/media/retired') return json({ items: s.items.filter((i) => i.retired) });
    if (u.pathname === '/p/media/retire' && method === 'POST') {
      const r = { retired: [], in_use: [], missing: [] };
      for (const id of body.ids) {
        const it = s.items.find((i) => i.id === id && !i.retired);
        if (!it) r.missing.push(id);
        else if (off(it) === 'ok') r.retired.push(id);
        else r.in_use.push({ id, pages: inUse(id) });
      }
      return json(r);
    }
    if (u.pathname === '/p/media/upload' && method === 'POST') {
      if (refuse) return ((r) => ((refuse = null), json({ error: r.error }, r.status)))(refuse);
      const id = `m${++s.n}`;
      const q = Object.fromEntries(u.searchParams);
      s.items.push({ id, kind: 'image', mime: body?.type ?? '', bytes: body?.size ?? 0, width: 800, height: 600, colour: '#112233', created_at: 10 + s.n,
        meta: { ...META, ...q, has_person: q.has_person === 'true', focal_x: +q.focal_x, focal_y: +q.focal_y } });
      return json({ id }, 201);
    }
    const m = /^\/p\/media\/items\/([\w]+)(\/meta|\/retire|\/restore)?$/.exec(u.pathname);
    const it = m && s.items.find((i) => i.id === m[1]);
    if (!it) return json({ error: 'not_found' }, 404);
    if (m[2] && m[2] !== '/meta' && uploadOnly) return json({ error: 'forbidden' }, 403);
    if (m[2] === '/retire') return it.retired ? json({ error: 'not_found' }, 404) : off(it) === 'ok' ? json(null, 204) : json({ error: 'in_use', pages: inUse(it.id) }, 409);
    if (m[2] === '/restore') return it.retired ? ((it.retired = false), json(null, 204)) : json({ error: 'not_found' }, 404);
    if (m[2] && method === 'POST') {
      if (uploadOnly) return json({ error: 'forbidden' }, 403);
      if (body.consent === 'generated' && body.has_person) return json({ error: 'refused' }, 422);
      return ((it.meta = body), json(null, 204));
    }
    const variants = [{ name: 'orig.jpg', mime: 'image/jpeg', width: it.width, height: it.height }, { name: 'w390.webp', mime: 'image/webp', width: 390, height: 293 }, { name: 'w390.jpg', mime: 'image/jpeg', width: 390, height: 293 }];
    return json({ item: it, variants, uses: s.uses[it.id] ?? [] });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.lines = () => s.calls.map((c) => `${c.method} ${c.path}`);
  return s;
}

export const png = (name) => new File([new Uint8Array([137, 80, 78, 71])], name, { type: 'image/png' });
