// Mock W6-07c seasons server (fixture product "Nocturne"). Requests go through the shell's
// real admin client (CSRF header real). `refuse`: the next PUT answers this 422 / 403;
// `denied`: every call is 403. `n` seeds that many seasons (cap tests).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/admin/api/seasons';
export const WINTER = {
  id: 'winter-lights', name: 'Winter Lights', start: { month: 12, day: 20 }, end: { month: 1, day: 5 },
  dark: { accent: '#d04060' }, light: { accent: '#a02040' }, banner: 'Nocturne winter hours',
};
export const SPRING = { id: 'spring', name: 'Spring', start: { month: 3, day: 1 }, end: { month: 3, day: 31 }, dark: {}, light: {}, banner: null };
const REFUSE = {
  overlap: { error: 'overlap', detail: "seasons 'winter-lights' and 'frost' overlap on 12/24" },
  contrast: { error: 'contrast', detail: "season 'winter-lights' (light): #ffffff on #a02040 is 3.10:1, needs 4.5:1", season: 'winter-lights', variant: 'light', pair: ['on-accent', 'accent'] },
  cap: { error: 'invalid', detail: 'at most 12 seasons, got 13' },
};

export function server({ refuse = '', denied = false, n = 0, active = 'winter-lights' } = {}) {
  const extra = Array.from({ length: n }, (_, i) => ({ ...SPRING, id: `s${i}`, name: `S${i}`, start: { month: 1 + (i % 12), day: 10 }, end: { month: 1 + (i % 12), day: 12 } }));
  const s = { calls: [], seasons: n ? extra : [WINTER, SPRING], refuse };
  const view = () => ({ seasons: s.seasons, today: '12-24', active: s.seasons.some((x) => x.id === active) ? active : null });
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (u !== B) return json({ error: 'not_found' }, 404);
    if (denied) return json({ error: 'forbidden' }, 403);
    if (method === 'GET') return json(view());
    if (method === 'PUT') {
      const r = s.refuse;
      s.refuse = '';
      if (r === 'denied') return json({ error: 'forbidden' }, 403);
      if (r) return json(REFUSE[r], 422);
      s.seasons = body.seasons;
      return json(view());
    }
    return json({ error: 'method' }, 405);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  /** The calls as `METHOD url` lines, for exact-list assertions. */
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}
