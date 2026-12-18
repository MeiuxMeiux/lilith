// Mock admin server for the keys panel (fixture product "Nocturne"). Routes are shaped
// exactly like V2-07 (vault: metadata only, PUT reads the raw body) and the K1-08 ledger
// (micro-dollars; raising a cap answers StepUp until a passkey assertion succeeds).
// Requests go through the shell's real admin client, so CSRF + step-up retry are real.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
const stepUp = () => json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });

export const PLUGINS = [
  { id: 'nocturne-mail', name: 'Nocturne Mail', secrets: ['nocturne_mail_token'] },
  { id: 'nocturne-art', name: 'Nocturne Art', secrets: ['nocturne_art_key', 'nocturne_mail_token', 'Bad Name'] },
];

const fp = (v) => [...v].reduce((h, c) => ((h * 31 + c.charCodeAt(0)) >>> 0), 7).toString(16).padStart(8, '0');
const metaOf = (name, v, ver) => ({
  name, fingerprint: v ? fp(v) : '', last4: v && v.length >= 12 ? v.slice(-4) : '', key_version: ver, updated_ms: 1795000000000, cleared: !v,
});

export function server({ steppedUp = false } = {}) {
  const s = { calls: [], stored: new Map(), caps: { 'nocturne.mail': 0, 'nocturne.art': 2_000_000 }, steppedUp };
  s.stored.set('nocturne_art_key', metaOf('nocturne_art_key', 'nocturne-art-0000-WXYZ', 1));
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' ? init.body : '';
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    const sec = /^\/admin\/api\/vault\/secrets\/(.+)$/.exec(u);
    const cap = /^\/admin\/api\/budgets\/(.+)$/.exec(u);
    if (method === 'GET' && u === '/admin/api/plugins') return json({ plugins: PLUGINS });
    if (method === 'GET' && u === '/admin/api/vault/secrets') return json({ secrets: [...s.stored.values()] });
    if (sec && method === 'PUT') {
      if (s.failPut) return json({ error: 'vault' }, 500);
      const name = decodeURIComponent(sec[1]);
      const m = metaOf(name, body, (s.stored.get(name)?.key_version ?? 0) + 1);
      s.stored.set(name, m);
      return json(m);
    }
    if (sec && method === 'DELETE') {
      const name = decodeURIComponent(sec[1]);
      const m = metaOf(name, '', s.stored.get(name)?.key_version ?? 1);
      s.stored.set(name, m);
      return json(m);
    }
    const t = /^\/admin\/api\/vault\/test\/(.+)$/.exec(u);
    if (t && method === 'POST') {
      const ok = !s.stored.get(decodeURIComponent(t[1]))?.cleared;
      return json({ name: decodeURIComponent(t[1]), ok, status: ok ? 200 : 401 });
    }
    if (method === 'GET' && u === '/admin/api/budgets') {
      return json({ month: '2026-11', scopes: [
        { scope: 'nocturne.mail', provider: 'mail', cap_micros: s.caps['nocturne.mail'], spent_micros: 0 },
        { scope: 'nocturne.art', provider: 'art', cap_micros: s.caps['nocturne.art'], spent_micros: 1_234_567 },
      ] });
    }
    if (cap && method === 'PUT') {
      const scope = decodeURIComponent(cap[1]);
      const want = JSON.parse(body).cap_micros;
      if (want > s.caps[scope] && !s.steppedUp) return stepUp();
      s.caps[scope] = want;
      return json({ scope, provider: scope.split('.')[1], cap_micros: want, spent_micros: scope === 'nocturne.art' ? 1_234_567 : 0 });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.stepUps = 0;
  s.api = client({
    fetch: s.fetch,
    csrf: () => 'csrf-nocturne',
    stepUp: async () => ((s.stepUps += 1), s.cancel ? false : ((s.steppedUp = true), true)),
  });
  return s;
}
