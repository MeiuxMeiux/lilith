// Site settings endpoints (W4-05b, lilithd; mocked in tests). Every call goes through the
// shell's client `.api` (CSRF header on PUT/POST). Saves are new revisions server-side.
// GET  /admin/api/site/settings                  -> { security_contact, indexnow, key, key_url }
// PUT  /admin/api/site/settings {security_contact, indexnow} -> same (422 bad_contact)
// POST /admin/api/site/settings/indexnow/rotate  -> same, with a new key
// The IndexNow key is public by protocol (the endpoint fetches /{key}.txt), so it is shown.
export const BASE = '/admin/api/site/settings';
export const ROTATE = '/admin/api/site/settings/indexnow/rotate';
const str = (v) => (typeof v === 'string' ? v : '');

/** The settings, shape-checked. */
export function shape(v) {
  return {
    contact: str(v?.security_contact),
    indexnow: v?.indexnow === true,
    key: str(v?.key),
    keyUrl: str(v?.key_url),
  };
}

/** Same rule as the server (security.rs contact_ok): mailto:user@host.tld or https://host.tld. */
export function contactOk(v) {
  if (!v || v.length > 256 || /[\s\p{Cc}]/u.test(v)) return false;
  if (v.startsWith('mailto:')) {
    const a = v.slice(7);
    const at = a.indexOf('@');
    const user = at < 0 ? '' : a.slice(0, at);
    const host = at < 0 ? '' : a.slice(at + 1);
    return user.length > 0 && host.includes('.') && !host.includes('@');
  }
  if (v.startsWith('https://')) {
    const h = v.slice(8);
    return h.length > 3 && h.includes('.');
  }
  return false;
}

export const load = async (api) => shape(await api.get(BASE));
export const save = async (api, contact, indexnow) => shape(await api.put(BASE, { security_contact: contact, indexnow }));
export const rotate = async (api) => shape(await api.post(ROTATE, {}));

/** Why a call failed, from the HTTP status (shell ApiError carries no body code). */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 422) return 'Use mailto:name@example.com or an https:// address.';
  if (e?.status === 403) return 'You no longer have access to site settings.';
  return e?.message || 'The request failed.';
}
