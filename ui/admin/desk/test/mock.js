// Mock editorial desk server (fixture product "Nocturne"), shaped like plugins/desk web.rs +
// web_act.rs + view.rs. Requests go through the shell's real admin client (real CSRF header).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const none = (status) => new Response(null, { status });
const para = (text) => ({ kind: 'rich_text', spans: [{ text }] });
export const STORY = {
  id: 's1', kind: 'news', state: 'pending', origin: 'human', headline: 'Nocturne opens <b>late</b>', byline: 'm-ash',
  splash: '', author: 'm-ash', updated_at: 1_790_000_000_000, lock: null,
  body: [{ kind: 'heading', level: 2, text: 'Doors' }, para('<script>window.pwned=1</script> at nine.'), { kind: 'image', key: 'k1' }],
};
export const CHECKS = [
  { id: 'headline', ok: true, blocking: true, detail: 'a headline' },
  { id: 'words', ok: false, blocking: true, detail: '7 of 300 words' },
  { id: 'momus', ok: false, blocking: false, detail: 'verdict heavy' },
];
const FROM = { accept: 'accepted', start: 'draft', submit: 'pending', return: 'draft', publish: 'published', reject: 'rejected' };

/** `stories` answers GET list; `act` answers moves; `lock` answers POST lock (409 = held by m-ivy). */
export function server({ stories = 200, perms = ['desk.*'], me = 'm-oak', story = STORY, checks = CHECKS, act = 200, lock = 200 } = {}) {
  const s = { calls: [], story: { ...story }, n: 0 };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    const base = `/p/desk/stories/${s.story.id}`;
    if (method === 'GET') {
      if (u === '/admin/api/nav') return json({ user: me, perms, spaces: [], panels: [] });
      if (u.startsWith('/p/desk/stories?')) return stories === 200 ? json([s.story]) : json({ error: 'nope' }, stories);
      if (u === base) return json(s.story);
      if (u === `${base}/checklist`) return json(checks);
      return none(404);
    }
    if (u === '/p/desk/stories') return json({ ...s.story, id: 's2', state: 'pitch', ...body });
    if (u === `${base}/edit`) return json((s.story = { ...s.story, ...body }));
    const m = u.match(/\/act\/(\w+)$/);
    if (m) return act === 200 ? json((s.story = { ...s.story, state: FROM[m[1]] })) : act === 422 ? json({ error: 'checklist', checks: checks.filter((c) => !c.ok && c.blocking) }, 422) : json({ error: 'nope' }, act);
    if (u === `${base}/lock`) return lock === 200 ? json({ holder: me, expires_at: 1_790_000_900_000 }) : json({ error: 'locked', holder: 'm-ivy', expires_at: 1_790_000_900_000 }, 409);
    if (u === `${base}/unlock`) return none(204);
    const tok = () => ({ link: { id: `l${++s.n}`, story_id: s.story.id, expires_at: 1_790_600_000_000 }, token: `tok-${s.n}` });
    if (u === `${base}/links`) return json(tok());
    if (/^\/p\/desk\/links\/l\d+\/rotate$/.test(u)) return json(tok());
    if (/^\/p\/desk\/links\/l\d+\/revoke$/.test(u)) return none(204);
    return none(404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.writes = () => s.calls.filter((c) => c.method !== 'GET');
  return s;
}
