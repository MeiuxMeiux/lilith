// Vault master key export (BETA-SEC-V7, apps/lilithd/src/vault_export.rs). Owner only:
// the server checks the live role, step-up and CSRF; with lilithd's `vault-export`
// feature off the path answers 404 `vault_export_off` and the panel shows nothing.
// The passphrase goes only into the POST body; the age file goes straight from the
// response to a Blob URL for one download and is never kept anywhere.

export const EXPORT = '/admin/api/vault/export';
export const PEOPLE = '/admin/api/users';
export const MIN_PASS = 12;
export const FILE = 'vault-master.age';

/** Live role check through the admin client; anything but owner (or a 403) is false. */
export async function isOwner(api) {
  try {
    return (await api.get(PEOPLE))?.me?.role === 'owner';
  } catch {
    return false;
  }
}

/**
 * One probe: a bare POST with no CSRF header and no passphrase. It can never export
 * (the server refuses it before reading a body) and, being outside the admin client,
 * never opens the passkey prompt. Only 404 `vault_export_off` means off.
 */
export async function exportOn(doFetch) {
  try {
    const res = await doFetch(EXPORT, { method: 'POST', credentials: 'same-origin', headers: { accept: 'application/json' } });
    if (res.status !== 404) return true;
    const body = await res.json().catch(() => null);
    return body?.error !== 'vault_export_off';
  } catch {
    return false;
  }
}

/** Local check before any request: length, then confirm. Returns an error text or ''. */
export function problem(pass, confirm) {
  if (typeof pass !== 'string' || pass.length < MIN_PASS) return `Use at least ${MIN_PASS} characters.`;
  if (pass !== confirm) return 'The two passphrases do not match.';
  return '';
}

/** POST through the admin client (CSRF, step-up prompt + one retry) -> the age file Blob. */
export async function exportKey(api, passphrase) {
  const res = await api.request(EXPORT, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ passphrase }),
  });
  return res.blob();
}

/** Hand a Blob to the browser as one download; false when the shell cannot download. */
export function save(blob, name = FILE) {
  if (typeof URL.createObjectURL !== 'function') return false;
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  URL.revokeObjectURL(a.href);
  return true;
}

/** Server refusals in plain language. */
export function reason(e) {
  const code = e?.body?.error;
  if (code === 'owner_only') return 'Only the owner can export the master key.';
  if (code === 'weak_passphrase') return `Use at least ${MIN_PASS} characters.`;
  return e?.message || 'The export failed.';
}
