// Mock A2-07 routes: edit a member, archive/restore (trips the member is still on, with the
// cap the server would give), and the rules document (422 on a bad ratio, like the plugin).
import { json } from './mock.js';

export const RULES = () => ({
  ratio: 8, junior_weight: 0, min_adults: 2, tier_adult: 'Adult', tier_junior: 'Junior crew',
  kinds: [{ kind: 'background', label: 'Background check' }, { kind: 'cpr', label: 'CPR / first aid' }],
  required: ['background'], roles: ['lead', 'crew'],
});

export function edits(s, method, p, body) {
  s.data.rules ??= RULES();
  if (p === '/rules' && method === 'GET') return json(s.data.rules);
  if (p === '/rules' && method === 'PUT') {
    if (!(body.ratio >= 1 && body.ratio <= 50)) return json({ error: 'invalid' }, 422);
    return json((s.data.rules = body));
  }
  const m = /^\/members\/([^/]+)(?:\/(archive|restore))?$/.exec(p);
  const mem = m && s.data.roster.members.find((x) => x.id === m[1]);
  if (!m || method !== 'POST') return null;
  if (!mem) return json({ error: 'not_found' }, 404);
  if (!m[2]) return json(Object.assign(mem, body));
  mem.archived = m[2] === 'archive';
  const trips = s.data.runs.runs.filter((r) => r.crew.some((a) => a.member === mem.id)).map((r) => ({ id: r.id, title: r.title, day: r.day, cap: 0, overbooked: 4 }));
  return json({ member: mem, trips });
}
