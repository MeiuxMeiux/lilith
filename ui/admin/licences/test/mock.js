// Mock licensing admin server (fixture product "Nocturne"), shaped like plugins/licensing
// routes.rs. Requests go through the shell's real admin client (real CSRF header). Writes
// answer 403 step_up until a step-up succeeds.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const FAR = 4102444799; // 2099-12-31
export const KEY = 'AAAAA-BBBBB-CCCCC-DDDDD-EEEE5';
const row = (o) => ({ key_id: 'a1', label: '', product: 'Nocturne', plan: 'studio', seats: 2, seats_used: 1, expires: FAR, created_at: 1790000000, revoked_at: null, revoked_reason: null, ...o });
export const KEYS = [
  row({ label: '<b>Spring</b> order' }),
  row({ key_id: 'b2', plan: 'solo', seats: 1, seats_used: 0, expires: 1700000000 }),
  row({ key_id: 'c3', revoked_at: 1790000000, revoked_reason: 'refunded' }),
];
const LEASES = [{ device: 'device-a', issued: 1790000000, expires: 1792592000, grace_days: 7, live: true }];

/** `status` answers the list GET; `fail` = [status, error] answers POSTs. */
export function server({ keys = KEYS, status = 200, fail = null, stepped = false } = {}) {
  const s = { calls: [], keys: keys.map((k) => ({ ...k })), steppedUp: stepped, status };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body, headers: new Headers(init.headers) });
    const B = '/p/licensing/admin';
    if (method === 'GET') {
      if (u === `${B}/keys`) return s.status === 200 ? json({ keys: s.keys }) : json({ error: 'forbidden' }, s.status);
      if (u === `${B}/public-key`) return json({ public_key: 'ed25519:00ff' });
      const k = s.keys.find((x) => u === `${B}/keys/${x.key_id}`);
      return k ? json({ key: k, leases: k.seats_used ? LEASES : [] }) : json({ error: 'not_found' }, 404);
    }
    if (!s.steppedUp) return json({ ok: false, error: 'step_up' }, 403);
    if (fail) return json({ ok: false, error: fail[1] }, fail[0]);
    if (u === `${B}/keys`) {
      s.keys.unshift(row({ ...body, key_id: 'new', seats_used: 0 }));
      return json({ ok: true, key_id: 'new', key: KEY });
    }
    const k = s.keys.find((x) => u === `${B}/keys/${x.key_id}/revoke`);
    if (!k) return json({ error: 'not_found' }, 404);
    Object.assign(k, { revoked_at: 1790000000, revoked_reason: body.reason });
    return json({ ok: true, key_id: k.key_id });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
