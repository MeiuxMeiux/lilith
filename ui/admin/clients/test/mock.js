// Mock clients registry (fixture product "Nocturne"), shaped like plugins/licensing
// routes_clients.rs. Requests go through the shell's real admin client (real CSRF header).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const row = (o) => ({ client_id: 'cl_a', name: 'Nocturne Studio', plan: 'studio', skin: 'nocturne', brand: '', keys_slot: 'nocturne-mail', channel: 'stable', key_id: 'a1b2c3d4e5f60718', licence: 'active', created_at: 1790000000, updated_at: 1790000000, ...o });
export const CLIENTS = [row({ name: '<b>Night</b> owl' }), row({ client_id: 'cl_b', key_id: null, licence: 'none', channel: 'beta', keys_slot: '' })];
const ACTIVITY = [
  { action: 'edited', changed: ['plan', 'keys_slot'], actor: 'owner', at: 1790086400 },
  { action: 'created', changed: ['name', 'plan'], actor: 'owner', at: 1790000000 },
];

/** `status` answers the list GET; `fail` = [status, error] answers POSTs. */
export function server({ clients = CLIENTS, status = 200, fail = null } = {}) {
  const s = { calls: [], clients: clients.map((c) => ({ ...c })), status };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body, headers: new Headers(init.headers) });
    const B = '/p/licensing/admin/clients';
    if (method === 'GET') {
      if (u === B) return s.status === 200 ? json({ clients: s.clients, channels: ['stable', 'beta'] }) : json({ error: 'forbidden' }, s.status);
      const c = s.clients.find((x) => u === `${B}/${x.client_id}`);
      return c ? json({ client: c, activity: ACTIVITY }) : json({ error: 'not_found' }, 404);
    }
    if (fail) return json({ ok: false, error: fail[1] }, fail[0]);
    const next = { ...body, key_id: body.licence || null, licence: body.licence ? 'active' : 'none' };
    if (u === B) {
      s.clients.unshift(row({ ...next, client_id: 'cl_new' }));
      return json({ ok: true, client_id: 'cl_new' });
    }
    const c = s.clients.find((x) => u === `${B}/${x.client_id}`);
    if (!c) return json({ error: 'not_found' }, 404);
    Object.assign(c, next, { updated_at: 1790086400 });
    return json({ ok: true, client_id: c.client_id });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}
