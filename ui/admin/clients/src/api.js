// Clients registry endpoints (plugins/licensing routes_clients.rs; mocked in tests). Every
// call goes through the shell's client `.api` (CSRF header on POST). Times are unix seconds.
// GET  /p/licensing/admin/clients        -> { clients: [Client], channels } (licensing.clients.view)
// GET  /p/licensing/admin/clients/{id}   -> { client, activity }            (licensing.clients.view)
// POST /p/licensing/admin/clients {Form} -> { ok, client_id }               (licensing.clients.manage)
// POST /p/licensing/admin/clients/{id} {Form} -> { ok, client_id }  (an edit = a new revision)
// Names are private: they appear in this admin panel only, never on a public page.
export const BASE = '/p/licensing/admin/clients';
export const FIELDS = ['name', 'plan', 'skin', 'brand', 'keys_slot', 'channel', 'licence'];
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);

export function shape(c) {
  return {
    client_id: str(c?.client_id), name: str(c?.name), plan: str(c?.plan), skin: str(c?.skin), brand: str(c?.brand),
    keys_slot: str(c?.keys_slot), channel: str(c?.channel) || 'stable', licence: str(c?.key_id),
    licence_state: str(c?.licence) || 'none', created_at: int(c?.created_at), updated_at: int(c?.updated_at),
  };
}

export async function list(api) {
  const v = await api.get(BASE);
  const channels = Array.isArray(v?.channels) && v.channels.every((x) => typeof x === 'string') ? v.channels : ['stable', 'beta'];
  return { clients: (Array.isArray(v?.clients) ? v.clients : []).map(shape).filter((c) => c.client_id), channels };
}
const one = (id) => `${BASE}/${encodeURIComponent(id)}`;

/** Timeline of one client, newest first: [{ action, changed: [field], actor, at }]. */
export async function activity(api, id) {
  const v = await api.get(one(id));
  return (Array.isArray(v?.activity) ? v.activity : []).map((a) => ({
    action: str(a?.action), changed: Array.isArray(a?.changed) ? a.changed.filter((x) => typeof x === 'string') : [], actor: str(a?.actor), at: int(a?.at),
  }));
}

/** The form as the request body; throws plain words when a field is off. */
export function request(d) {
  const t = Object.fromEntries(FIELDS.map((k) => [k, String(d?.[k] ?? '').trim()]));
  if (!t.name || t.name.length > 80) throw new Error('Enter a name of up to 80 characters.');
  const slug = /^[a-z0-9._-]{0,48}$/;
  if (!t.plan || !slug.test(t.plan)) throw new Error('Plan is a short lowercase id, like studio.');
  for (const [k, word] of [['skin', 'Skin'], ['brand', 'Brand pack'], ['keys_slot', 'Keys slot']]) if (!slug.test(t[k])) throw new Error(`${word} is a short lowercase id.`);
  if (/^[0-9A-Z]{5}(-[0-9A-Z]{5}){4}$/i.test(t.keys_slot.replace(/_/g, '-'))) throw new Error('Keys slot is the name of a vault slot, never a key.');
  t.licence = t.licence.toLowerCase();
  if (!/^[0-9a-f]{0,16}$/.test(t.licence)) throw new Error('Licence is a key id from the Licences panel.');
  return t;
}

export const create = async (api, form) => str((await api.post(BASE, request(form)))?.client_id);
export const edit = (api, id, form) => api.post(one(id), request(form));

export const day = (secs) => (secs ? new Date(secs * 1000).toISOString().slice(0, 10) : '');

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  const err = e?.body?.error;
  if (e?.status === 401 || e?.status === 403) return 'Your role cannot do that.';
  if (e?.status === 404) return 'That client was not found.';
  if (err === 'unknown_licence') return 'No licence has that key id.';
  if (e?.status === 400) return `The server refused that value${typeof err === 'string' ? ` (${err})` : ''}.`;
  return e?.message || 'The request failed.';
}
