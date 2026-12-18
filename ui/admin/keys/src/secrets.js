// Vault key cards: one card per secret name a plugin manifest declares (`secrets = [..]`,
// crates/lilith-sdk/src/manifest.rs), joined with the V2-07 vault metadata. The vault API
// is write-only: responses carry name, fingerprint, last4, key_version, updated_ms and
// cleared, never a value. `meta()` keeps only those fields, so even a misbehaving
// server cannot make this client hold or render a value.

export const PLUGINS = '/admin/api/plugins';
export const VAULT = '/admin/api/vault';
const NAME = /^[a-z][a-z0-9_.-]{0,95}$/;
const path = (name) => name.split('/').map(encodeURIComponent).join('/');
export const secretUrl = (name) => `${VAULT}/secrets/${path(name)}`;
export const testUrl = (name) => `${VAULT}/test/${path(name)}`;

/** Server metadata -> the only fields the UI may keep (null when the secret is unknown). */
export function meta(m) {
  if (!m || typeof m !== 'object') return null;
  const fingerprint = typeof m.fingerprint === 'string' ? m.fingerprint : '';
  return {
    fingerprint,
    last4: typeof m.last4 === 'string' ? m.last4.slice(-4) : '',
    keyVersion: Number.isInteger(m.key_version) ? m.key_version : 0,
    updatedMs: Number.isFinite(m.updated_ms) ? m.updated_ms : 0,
    cleared: m.cleared === true || fingerprint === '',
  };
}

/** 'unset' (never stored), 'cleared' (stored then cleared) or 'set'. */
export const statusOf = (m) => (!m ? 'unset' : m.cleared ? 'cleared' : 'set');

/** Plugin manifests + vault list -> cards, one per declared name (first plugin wins). */
export function cards(plugins = [], secrets = []) {
  const known = new Map(secrets.filter((s) => typeof s?.name === 'string').map((s) => [s.name, s]));
  const seen = new Set();
  const out = [];
  for (const p of plugins) {
    if (typeof p?.id !== 'string') continue;
    for (const name of Array.isArray(p.secrets) ? p.secrets : []) {
      if (typeof name !== 'string' || !NAME.test(name) || seen.has(name)) continue;
      seen.add(name);
      out.push({ name, plugin: p.id, pluginName: String(p.name ?? p.id), meta: meta(known.get(name)) });
    }
  }
  return out;
}

/** GET manifests and vault metadata through the shell's admin client. */
export async function inventory(api) {
  const [p, v] = await Promise.all([api.get(PLUGINS), api.get(`${VAULT}/secrets`)]);
  return cards(p?.plugins, v?.secrets);
}

/** PUT the pasted value as the raw body (V2-07 reads bytes). Returns metadata only. */
export async function setSecret(api, name, value) {
  if (typeof value !== 'string' || !value.trim()) throw new Error('Paste a key first.');
  const res = await api.request(secretUrl(name), {
    method: 'PUT',
    headers: { 'content-type': 'text/plain; charset=utf-8' },
    body: value,
  });
  return meta(await res.json());
}

export const clearSecret = async (api, name) => meta(await api.del(secretUrl(name)));

/** One cheap provider call on the server (egress + ledger). -> {ok, status}. */
export async function testSecret(api, name) {
  const r = await api.post(testUrl(name), {});
  return { ok: r?.ok === true, status: Number.isInteger(r?.status) ? r.status : 0 };
}
