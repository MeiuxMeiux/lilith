// Role matrix endpoints (W3-05c, lilithd; mocked in tests). Every call goes through the
// shell's client `.api` (CSRF header on writes, step-up prompt + one retry on 401).
// Roles are never dropped: there is no delete-role call.
// GET    /admin/api/roles                     -> { perms: [id], roles: [{name, builtin, perms}] }
// POST   /admin/api/roles  { from, name }     -> 201 { name }  (409 role_exists | builtin_role, 400 invalid)
// PUT    /admin/api/roles/{name}/perms/{perm} -> { ok, held: true }  (409 builtin_role)
// DELETE /admin/api/roles/{name}/perms/{perm} -> { ok, held: false }
export const BASE = '/admin/api/roles';
const strs = (v) => (Array.isArray(v) ? v.filter((x) => typeof x === 'string') : []);

/** The matrix, shape-checked: perms (rows) and roles (columns, built-in first). */
export async function load(api) {
  const v = await api.get(BASE);
  const roles = (Array.isArray(v?.roles) ? v.roles : [])
    .filter((r) => typeof r?.name === 'string' && r.name)
    .map((r) => ({ name: r.name, builtin: r.builtin === true, perms: new Set(strs(r.perms)) }));
  roles.sort((a, b) => Number(b.builtin) - Number(a.builtin));
  return { perms: strs(v?.perms), roles };
}

/** Copy preset `from` into a new custom role `name`. */
export const copy = (api, from, name) => api.post(BASE, { from, name });

/** Grant (on) or revoke (off) one perm on a custom role (one literal route per method). */
export function setPerm(api, role, perm, on) {
  const r = encodeURIComponent(role);
  const p = encodeURIComponent(perm);
  if (on) return api.put(`/admin/api/roles/${r}/perms/${p}`, {});
  return api.del(`/admin/api/roles/${r}/perms/${p}`);
}

/** A role name the server will take: lowercase letter, then a-z 0-9 _, <= 64 chars. */
export const validName = (s) => /^[a-z][a-z0-9_]{0,63}$/.test(s);

/** Why a write failed, from the HTTP status (shell ApiError carries no body code). */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 409) return 'That name is taken, or the role is built-in and cannot change.';
  if (e?.status === 400) return 'Role names are lowercase letters, digits and _, starting with a letter.';
  if (e?.status === 404) return 'That role no longer exists.';
  if (e?.status === 403) return 'You can only hand out permissions you hold yourself.';
  return e?.message || 'The request failed.';
}
