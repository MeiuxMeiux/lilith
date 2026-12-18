// Mock funnels admin server (fixture product "Nocturne"), shaped like plugins/funnels
// web/{admin,edit,index}.rs: every answer is { ok, data }. Requests go through the shell's
// real admin client (real CSRF header).
import { client } from '../../shell/src/api.js';

const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const ok = (data) => json({ ok: true, data });
const v = (id, label, o = {}) => ({ id, label, weight: 100, state: 'draft', headline: `${label} words`, text: 't', button: 'Go', consent: '', ...o });
export function funnel(slug = 'wait', title = 'Nocturne waitlist') {
  return {
    slug, title,
    steps: [
      { id: 's0', pos: 0, kind: 'landing', variants: [v('v0', 'A')] },
      { id: 's1', pos: 1, kind: 'capture', variants: [v('v1', 'A', { consent: 'I agree.' })] },
      { id: 's2', pos: 2, kind: 'thank_you', variants: [v('v2', 'A')] },
    ],
  };
}
export const STARTERS = ['waitlist', 'download', 'newsletter', 'launch'];

/** `status` answers the list GET; `fail` = [status, error] answers every POST; `leads` false = 403;
 *  `passkey` = whether the step-up prompt succeeds (export needs one). */
export function server({ funnels = [funnel()], status = 200, fail = null, leads = true, passkey = true } = {}) {
  const s = { calls: [], prompts: 0, stepped: false, funnels: funnels.map((f) => structuredClone(f)), status, leadRows: [{ id: 'l1', email: 'f***@example.test', status: 'new' }] };
  const find = (slug) => s.funnels.find((f) => f.slug === slug);
  const live = (f) => f.steps.some((st) => st.variants.some((x) => x.state === 'live'));
  s.fetch = async (url, init = {}) => {
    const u = String(url).replace('/p/funnels/admin', '');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: String(url), method, body, headers: new Headers(init.headers) });
    if (method === 'GET') {
      if (u === '/index/list') return s.status === 200 ? ok({ funnels: s.funnels.map((f) => ({ slug: f.slug, title: f.title, live: live(f) })), starters: STARTERS }) : json({ ok: false, error: 'forbidden' }, s.status);
      const [, slug, what] = u.split('/');
      const f = find(slug);
      if (!f) return json({ ok: false, error: 'no_funnel' }, 404);
      if (what === 'detail') return ok(f);
      if (u.endsWith('/leads/export')) {
        if (!s.stepped) return new Response('{"ok":false,"error":"step_up_required"}', { status: 401, headers: { 'www-authenticate': 'StepUp max_age=300' } });
        return new Response('address,status,consent,day\r\n"fern@example.test","new","I agree.","2026-12-17"\r\n', { headers: { 'content-type': 'text/csv' } });
      }
      if (what === 'stats') return ok({ steps: f.steps.map((st, i) => ({ id: st.id, views: [10, 4, 2][i], leads: i === 1 ? 2 : 0, rate: i === 1 ? 0.5 : 0, reach: [1, 0.4, 0.2][i] })), leads: 2, conversion: 0.2 });
      return leads ? ok({ leads: s.leadRows }) : json({ ok: false, error: 'forbidden' }, 403);
    }
    if (fail) return json({ ok: false, error: fail[1] }, fail[0]);
    if (u === '/index/new') {
      if (find(body.slug)) return json({ ok: false, error: 'taken' }, 409);
      s.funnels.unshift(funnel(body.slug, body.title));
      return ok({ slug: body.slug });
    }
    const [, a, b, c] = u.split('/');
    if (b === 'live') {
      find(a).steps.forEach((st) => st.variants.forEach((x) => (x.state = body.live ? 'live' : 'draft')));
      return ok({ live: body.live, changed: 3 });
    }
    const all = s.funnels.flatMap((f) => f.steps.flatMap((st) => st.variants.map((x) => [st, x])));
    if (a === 'variant' && c === 'copy') return (Object.assign(all.find(([, x]) => x.id === b)[1], body), ok({ id: b }));
    if (a === 'variant' && c === 'duplicate') {
      const [st, x] = all.find(([, y]) => y.id === b);
      st.variants.push({ ...x, id: `${b}b`, label: 'B', state: 'draft' });
      return ok({ id: `${b}b` });
    }
    if (a === 'lead') return (Object.assign(s.leadRows.find((l) => l.id === b), body), ok({ id: b, status: body.status }));
    return json({ ok: false, error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne', stepUp: async () => (s.prompts++, (s.stepped = passkey)) });
  return s;
}
