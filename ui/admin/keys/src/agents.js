// Agent keys (apps/lilithd/src/wire/agents.rs): tokens an AI agent uses on POST /mcp.
// GET lists metadata only (403 = no agents.manage: the card hides). Mint and revoke go
// through the admin client (CSRF, step-up prompt + one retry). The token arrives once in
// the mint answer; it is shown, copied on request, and dropped when the card closes.

export const AGENTS = '/admin/api/agents';
export const DAYS = [30, 90, 365];

/** The closed scope list (lilith-auth Scope), with plain words. */
export const SCOPES = [
  ['content.view', 'Read pages'],
  ['content.edit', 'Edit page blocks (a live page changes at once)'],
  ['content.publish', 'Publish, schedule or unpublish pages'],
  ['comments.moderate', 'Moderate comments'],
  ['support.view', 'Read support tickets'],
  ['support.reply', 'Reply to support tickets'],
  ['users.view', 'See people'],
  ['audit.view', 'Read the audit log'],
];
/** Ticked on a new key: read and edit, never publish. */
export const DEFAULT = ['content.view', 'content.edit'];

/** The list, or null when the caller may not manage agent keys (403). */
export async function listKeys(api) {
  try {
    return (await api.get(AGENTS))?.tokens ?? [];
  } catch (e) {
    if (e?.status === 403) return null;
    throw e;
  }
}

/** Mint -> `{id, token, expires_ms}`. */
export async function mintKey(api, label, scopes, days) {
  const res = await api.request(AGENTS, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ label, scopes, days }),
  });
  return res.json();
}

export async function revokeKey(api, id) {
  await api.request(`${AGENTS}/${encodeURIComponent(id)}`, { method: 'DELETE' });
}

/** One row's state word at `now`. */
export function status(t, now = Date.now()) {
  if (t.revoked_ms) return 'Revoked';
  if (t.expires_ms <= now) return 'Expired';
  return 'Active';
}

/** A local check before any request: an error text or ''. */
export function problem(label, scopes) {
  const l = (label ?? '').trim();
  if (!l || l.length > 64) return 'Name the key (1 to 64 characters), for example the computer it lives on.';
  if (!scopes.length) return 'Tick at least one permission.';
  return '';
}

/** Server refusals in plain language. */
export function reason(e) {
  const code = e?.body?.error;
  if (code === 'forbidden') return 'You need every permission you tick, and the right to manage agent keys.';
  if (code === 'forbidden_scope' || code === 'unknown_scope') return 'That permission cannot be given to a key.';
  if (code === 'bad_label') return 'Name the key (1 to 64 characters).';
  if (code === 'unknown_token') return 'That key no longer exists.';
  return e?.message || 'That did not work.';
}
