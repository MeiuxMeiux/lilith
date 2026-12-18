// Mock ideas board (fixture product "Nocturne"), shaped like the DS-61 lilithd API.
// Requests go through the shell's real admin client.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/admin/api/roadmap';

export function server({ manage = false, voting = false } = {}) {
  const s = { calls: [], voting, manage };
  s.items = [
    { id: 'nocturne-queue', title: 'Nocturne offline queue', status: 'later', public: true, tags: [], votes: 2, mine: false },
    { id: 'nocturne-notes', title: 'Nocturne staff notes', status: 'next', public: false, tags: [], votes: 0, mine: false },
  ];
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body });
    if (method === 'GET' && u === `${B}/items`) {
      const items = s.manage ? s.items : s.items.filter((i) => i.public);
      return json({ voting: s.voting, manage: s.manage, items });
    }
    if (method === 'PUT' && u === `${B}/voting`) return s.manage ? json({ on: (s.voting = body.on) }) : json({ error: 'forbidden' }, 403);
    const m = /^\/admin\/api\/roadmap\/items\/([^/]+)\/(vote|public)$/.exec(u);
    const it = m && s.items.find((i) => i.id === decodeURIComponent(m[1]));
    if (!it) return json({ error: 'no_item' }, 404);
    if (m[2] === 'public') return (it.public = body.public), json({ item: it.id, public: it.public });
    if (!s.voting) return json({ error: 'voting_off' }, 409);
    const cast = !it.mine;
    if (cast) (it.mine = true), (it.votes += 1);
    return json({ item: it.id, votes: it.votes, mine: true, cast });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}
