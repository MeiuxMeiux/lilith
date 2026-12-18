// Mock coin admin server (fixture product "Nocturne"), shaped like plugins/coin routes.rs.
// Requests go through the shell's real admin client (real CSRF header). Writes answer
// 403 step_up until a step-up succeeds. No test here reaches a real provider.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const COINS = [
  { slug: 'brass', label: '<b>Brass</b>', link: 'https://coins.nocturne.example/noct', provider: 'https://coins.nocturne.example', key_id: 7, key_slug: 'noct', token: 'coin_token', front: null, back: null, destination: 'https://nocturne.example/listen', shown: true, has_token: true, history: [] },
  { slug: 'key', label: 'Door key', link: 'https://coins.nocturne.example/door', provider: 'https://coins.nocturne.example', key_id: 8, key_slug: 'door', token: null, front: null, back: null, destination: 'https://nocturne.example/book', shown: false, has_token: false, history: [] },
];

/** `status` answers the overview GET; `fail` answers POSTs; `stepped` starts stepped up. */
export function server({ coins = COINS, status = 200, fail = 0, stepped = false } = {}) {
  const s = { calls: [], coins: coins.map((c) => ({ ...c })), steppedUp: stepped };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body, headers: new Headers(init.headers) });
    if (method === 'GET' && u === '/p/coin/admin') return status === 200 ? json({ coins: s.coins }) : json({ error: 'forbidden' }, status);
    if (method !== 'POST') return json({}, 404);
    if (fail) return json({ ok: false, error: 'provider' }, fail);
    if (!s.steppedUp) return json({ ok: false, error: 'step_up' }, 403);
    if (u === '/p/coin/admin/coins') return json({ ok: true, coin: { slug: body.slug, label: body.label, link: `${body.provider}/${body.key_slug}`, destination: body.destination } });
    const m = /^\/p\/coin\/admin\/coins\/([^/]+)\/repoint$/.exec(u);
    if (m) return json({ ok: true, old: 'x', destination: body.destination });
    return json({}, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
