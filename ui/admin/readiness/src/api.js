// Setup readiness (DD-11 over DD-14's contract; mocked in tests until the routes land).
// Plugins register checks; a switch lists the checks it needs and the server refuses to
// turn it on while any is red. The owner may override (fresh passkey via the shell client's
// step-up retry, a reason, audited); an overridden switch stays listed with its red checks.
// GET /admin/api/readiness -> { checks: [{ id, label, ok, reason?, fix? }],
//                               switches: [{ key, label, on, needs: [id], override?: { by, at, reason } }] }
// PUT /admin/api/switches/{key} { on, override?, reason? } -> { key, on, override? }
//     409 { error: 'not_ready', red: [id] }   403 { error: 'forbidden' } (override is owner-only)
export const BASE = '/admin/api';
export const REASON_MIN = 10;
const ID = /^[a-z0-9][a-z0-9._-]{0,63}$/;
const FIX = /^(#\/|\/admin(\/|$|#))[^\s"<>]*$/;
const str = (v, n = 160) => (typeof v === 'string' ? v.slice(0, n) : '');
const arr = (v) => (Array.isArray(v) ? v : []);

export const check = (c) => ({ id: c.id, label: str(c.label, 80) || c.id, ok: c.ok === true, reason: str(c.reason), fix: FIX.test(str(c.fix, 200)) ? c.fix : '' });
const override = (o) => (o && typeof o === 'object' ? { by: str(o.by, 60) || 'Owner', at: str(o.at, 25), reason: str(o.reason, 200) } : null);
export const sw = (s) => ({ key: s.key, label: str(s.label, 80) || s.key, on: s.on === true, needs: arr(s.needs).filter((n) => ID.test(str(n))), override: override(s.override) });

/** The checklist and switches, cleaned (junk ids dropped, unsafe fix links blanked). */
export function state(v) {
  const checks = arr(v?.checks).filter((c) => ID.test(str(c?.id))).map(check);
  const switches = arr(v?.switches).filter((s) => ID.test(str(s?.key))).map(sw);
  return { checks, switches };
}

/** The red checks a switch still needs (unknown ids count red: the server could not vouch). */
export function red(s, checks) {
  return s.needs.filter((id) => !checks.find((c) => c.id === id)?.ok).map((id) => checks.find((c) => c.id === id) ?? { id, label: id, ok: false, reason: '', fix: '' });
}

export const load = async (api) => state(await api.get(`${BASE}/readiness`));

/** Set a switch. a `reason` string (even empty) makes it an owner override (step-up runs in the client). */
export async function setSwitch(api, key, on, reason = null) {
  const body = { on: on === true };
  if (reason !== null) {
    if (String(reason).trim().length < REASON_MIN) throw Object.assign(new Error(`Give a reason of at least ${REASON_MIN} characters.`), { kind: 'input' });
    Object.assign(body, { override: true, reason: String(reason).trim() });
  }
  const v = await api.put(`${BASE}/switches/${encodeURIComponent(key)}`, body);
  return { on: v?.on === true, override: override(v?.override) };
}

/** Why a call failed, in plain words. */
export function why(e, checks = []) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 409 && e?.body?.error === 'not_ready') {
    const names = arr(e.body.red).map((id) => checks.find((c) => c.id === id)?.label ?? id);
    return `Still not ready: ${names.join(', ') || 'a check is red'}.`;
  }
  if (e?.status === 403) return 'Only the owner can turn this on before every check is green.';
  return e?.message || 'The request failed.';
}
