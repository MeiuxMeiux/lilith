// Mock W7-04a pages server (fixture product "Nocturne"). Requests go through the shell's
// real admin client (CSRF header real). Options: perms (nav perms), refuse (the next PUT
// blocks answers 409 | 422 | 413 | 403), denied (every pages call 403). Create/meta: slug
// home | about = 409 slug_taken, a slug with a dot = 422 bad_slug; a created page gets id 9.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/admin/api/pages';
export const NAV = '/admin/api/nav';
export const ROOTS = [
  { id: 1, slug: 'home', title: 'Home', status: 'published', children: 0 },
  { id: 2, slug: 'about', title: 'About Nocturne', status: 'draft', children: 2 },
];
export const KIDS = { 2: [
  { id: 3, slug: 'team', title: 'Team', status: 'scheduled', children: 0 },
  { id: 4, slug: 'old', title: 'Old notes', status: 'archived', children: 0 },
] };
export const BLOCKS = [
  { kind: 'heading', level: 1, text: 'About Nocturne' },
  { kind: 'rich_text', spans: [{ text: 'Night ', marks: [] }, { text: 'radio', marks: ['bold', { link: { href: '/radio' } }] }] },
  { kind: 'image', src: '/media/moon.webp', alt: 'A full moon' },
  { kind: 'quote', text: 'Quiet hours.', cite: null },
];
const rev = (n, from = null) => ({ rev: n, author: 'editor', restored_from: from, created_at: 0, blocks: [] });

export function server({ perms = ['content.view', 'content.edit', 'content.publish'], refuse = '', denied = false } = {}) {
  const s = { calls: [], nodes: {}, refuse, rev: 3, blocks: structuredClone(BLOCKS), status: 'draft', revs: [rev(2), rev(3)] };
  const node = (id) => ({ id: String(id), parent: '', kind: 'page', slug: 'about', title: 'About Nocturne', position: 1, status: s.status, publish_at: null, published_at: null, ...s.nodes[id] });
  const page = (id) => ({ node: node(id), rev: s.rev, blocks: s.blocks });
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (u === NAV) return json({ entries: [], perms });
    const slugErr = (v) => (['home', 'about'].includes(v) ? json({ error: 'slug_taken' }, 409) : /\./.test(v ?? '') ? json({ error: 'bad_slug' }, 422) : null);
    if (!u.startsWith(B)) return json({ error: 'not_found' }, 404);
    if (denied) return json({ error: 'forbidden' }, 403);
    if (u === B && method === 'POST') return slugErr(body.slug) ?? ((s.nodes[9] = { parent: body.parent, slug: body.slug, title: body.title, kind: body.kind ?? 'page' }), json(node(9), 201));
    const m = /^\/admin\/api\/pages(?:\?parent=(\d*)|\/(\d+)(\/\w+)?)$/.exec(u);
    if (!m) return json({ error: 'not_found' }, 404);
    const [, parent, id, tail = ''] = m;
    if (parent !== undefined) return json(parent ? KIDS[parent] ?? [] : ROOTS);
    if (method === 'GET' && !tail) return json(page(id));
    if (method === 'GET' && tail === '/history') return json({ revs: [...s.revs].reverse() });
    if (method === 'PUT' && tail === '/blocks') {
      const r = s.refuse;
      s.refuse = '';
      if (r === '403') return json({ error: 'forbidden' }, 403);
      if (r === '409' || body.base_rev !== s.rev) return json({ error: 'stale', current: s.rev + 1 }, 409);
      if (r === '422') return json({ error: 'bad_block', index: 1, reason: 'unrenderable' }, 422);
      if (r === '413') return json({ error: 'too_large' }, 413);
      s.blocks = body.blocks;
      s.revs.push(rev(++s.rev));
      return json({ rev: s.rev, restored_from: null });
    }
    if (method === 'POST' && tail === '/status') {
      if (s.status === 'archived' && body.to === 'scheduled') return json({ error: 'bad_transition', from: 'archived', to: 'scheduled' }, 409);
      return (s.status = body.to), json({ node: node(id) });
    }
    if (method === 'PUT' && tail === '/meta') return slugErr(body.slug) ?? ((s.nodes[id] = { ...s.nodes[id], ...body }), json(node(id)));
    if (method === 'POST' && tail === '/restore') return s.revs.push(rev(++s.rev, body.rev)), json({ rev: s.rev, restored_from: body.rev });
    return json({ error: 'method' }, 405);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  /** The calls as `METHOD url` lines, for exact-list assertions. */
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}
