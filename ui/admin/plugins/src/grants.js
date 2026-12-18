// Default grants a plugin asks for (P11, SECURITY-REVIEW-1). A manifest's
// `[[permissions]]` names `{ id, default_roles }`; enabling the plugin hands each listed
// role that permission. The plugin picks those roles, so the card shows them before the
// switch, and asks first when any reaches past admin (editor, moderator, support, member).
// owner already holds `*` and is never listed; unknown roles are shown as-is.

export const ROLES = ['admin', 'editor', 'moderator', 'support', 'member'];
const list = (v) => (Array.isArray(v) ? v : []);

/** `[{ id, roles }]` with ids and roles as strings, empty ids dropped. */
export const grants = (p) =>
  list(p?.permissions)
    .map((g) => ({ id: String(g?.id ?? ''), roles: list(g?.default_roles).map(String) }))
    .filter((g) => g.id);

/** One plain line per grant. */
export function grantText(g) {
  if (!g.roles.length) return `${g.id}: nobody gets it until an owner grants it.`;
  return `${g.id}: given to ${g.roles.join(', ')} when it is turned on.`;
}

/** Roles beyond admin that some grant reaches, in role order (unknown roles last). */
export function wide(p) {
  const seen = new Set(grants(p).flatMap((g) => g.roles).filter((r) => r !== 'admin'));
  const known = ROLES.filter((r) => seen.has(r));
  return [...known, ...[...seen].filter((r) => !ROLES.includes(r)).sort()];
}
