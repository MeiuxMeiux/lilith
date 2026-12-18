// Licence endpoints (plugins/licensing routes.rs; mocked in tests). Every call goes
// through the shell's client `.api` (CSRF header on POST). Writes need a fresh passkey: a
// 403 step_up runs the injected `stepUp()` and retries once. Times are unix seconds.
// GET  /p/licensing/admin/keys               -> { keys: [Key] }       (licensing.view)
// GET  /p/licensing/admin/keys/{id}          -> { key, leases }       (licensing.view)
// GET  /p/licensing/admin/public-key         -> { public_key }        (licensing.view)
// POST /p/licensing/admin/keys {New}         -> { ok, key_id, key }   (licensing.issue)
// POST /p/licensing/admin/keys/{id}/revoke {reason} -> { ok, key_id } (licensing.revoke)
// `key` is in the issue answer only: the server keeps a hash, so it cannot be read again.
export const BASE = '/p/licensing/admin';
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);

export function shape(k) {
  return {
    key_id: str(k?.key_id), label: str(k?.label), product: str(k?.product), plan: str(k?.plan),
    seats: int(k?.seats), seats_used: int(k?.seats_used), expires: int(k?.expires), created_at: int(k?.created_at),
    revoked_at: Number.isSafeInteger(k?.revoked_at) ? k.revoked_at : null, revoked_reason: str(k?.revoked_reason),
  };
}

export async function list(api) {
  const v = await api.get(`${BASE}/keys`);
  return (Array.isArray(v?.keys) ? v.keys : []).map(shape).filter((k) => k.key_id);
}
const one = (id) => `${BASE}/keys/${encodeURIComponent(id)}`;

/** The leases of one key: [{ device, issued, expires, live }], newest first. */
export async function leases(api, id) {
  const v = await api.get(one(id));
  return (Array.isArray(v?.leases) ? v.leases : []).map((l) => ({ device: str(l?.device), issued: int(l?.issued), expires: int(l?.expires), live: l?.live === true }));
}
export const publicKey = async (api) => str((await api.get(`${BASE}/public-key`))?.public_key);

export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';
const cancelled = () => Object.assign(new Error('Passkey confirmation was cancelled, so nothing changed.'), { kind: 'step_up_cancelled' });
async function stepped(go, stepUp) {
  try {
    return await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw cancelled();
    return go();
  }
}

/** Issue a key; resolves to { key_id, key } with the human key, shown once. */
export async function issue(api, body, stepUp) {
  const v = await stepped(() => api.post(`${BASE}/keys`, body), stepUp);
  return { key_id: str(v?.key_id), key: str(v?.key) };
}
export const revoke = (api, id, reason, stepUp) => stepped(() => api.post(`${one(id)}/revoke`, { reason }), stepUp);

/** The issue form as the request body; throws plain words when a field is off. */
export function request(d, now = Date.now()) {
  const t = Object.fromEntries(Object.entries(d).map(([k, v]) => [k, String(v ?? '').trim()]));
  if (!t.product || !t.plan) throw new Error('Enter a product and a plan.');
  if (!/^[1-9][0-9]{0,5}$/.test(t.seats) || Number(t.seats) > 100000) throw new Error('Devices is a whole number from 1 to 100000.');
  const expires = Date.parse(`${t.until}T23:59:59Z`) / 1000; // through the end of that UTC day
  if (!Number.isSafeInteger(expires)) throw new Error('Pick the day the licence ends.');
  if (expires * 1000 <= now) throw new Error('The end day must be in the future.');
  return { product: t.product, plan: t.plan, seats: Number(t.seats), expires, label: t.label };
}

export const day = (secs) => (secs ? new Date(secs * 1000).toISOString().slice(0, 10) : '');

/** Where a key stands: revoked | expired | active. */
export const state = (k, now = Date.now()) => (k.revoked_at !== null ? 'revoked' : k.expires * 1000 <= now ? 'expired' : 'active');

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  const err = e?.body?.error;
  if (e?.status === 401 || (e?.status === 403 && err !== 'step_up')) return 'Your role cannot do that.';
  if (e?.status === 409) return err === 'revoked' ? 'This licence was already revoked.' : 'Licensing has no signing key yet. Switch the plugin off and on again.';
  if (e?.status === 404) return 'That licence was not found.';
  if (e?.status === 400) return `The server refused that value${typeof err === 'string' ? ` (${err})` : ''}.`;
  return e?.message || 'The request failed.';
}
