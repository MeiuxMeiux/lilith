// Held inbox endpoints (W3-06b, lilithd; mocked in tests). Every call goes through the
// shell's client `.api` (CSRF header on POST). Rows are never deleted: release replays
// the form once, discard only marks it. Field values are user input: render as text.
// GET  /admin/api/held                    -> { held: [{id, route, verdict, score, reason, held_ms, fields}] }
// POST /admin/api/held/{id}/release       -> { ok, decision: 'released' }  (409 already_reviewed, 502 replay_failed)
// POST /admin/api/held/{id}/discard-mark  -> { ok, decision: 'discarded' }
export const BASE = '/admin/api/held';
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);

/** One row, shape-checked; fields become [name, value] string pairs. */
export function shape(r) {
  const f = r && typeof r.fields === 'object' && r.fields ? r.fields : {};
  return {
    id: str(r?.id),
    route: str(r?.route),
    verdict: str(r?.verdict),
    score: int(r?.score),
    reason: str(r?.reason),
    held_ms: int(r?.held_ms),
    fields: Object.entries(f).map(([k, v]) => [String(k), typeof v === 'string' ? v : JSON.stringify(v)]),
  };
}

/** Open rows, oldest first (the server orders them; sorted again so it holds). */
export async function list(api) {
  const v = await api.get(BASE);
  const rows = (Array.isArray(v?.held) ? v.held : []).map(shape).filter((r) => r.id);
  return rows.sort((a, b) => a.held_ms - b.held_ms);
}

/** POST release | discard for one row (one literal route each, for the ui_parity scan). */
export function decide(api, id, act) {
  const e = encodeURIComponent(id);
  if (act === 'release') return api.post(`/admin/api/held/${e}/release`, {});
  if (act === 'discard') return api.post(`/admin/api/held/${e}/discard-mark`, {});
  throw new Error(`unknown decision ${act}`);
}

/** Plain-words age of a hold: "just now", "5 minutes ago", "3 hours ago", "2 days ago". */
export function age(heldMs, now) {
  const s = Math.max(0, Math.floor((now - heldMs) / 1000));
  const unit = (n, w) => `${n} ${w}${n === 1 ? '' : 's'} ago`;
  if (s < 60) return 'just now';
  if (s < 3600) return unit(Math.floor(s / 60), 'minute');
  if (s < 86400) return unit(Math.floor(s / 3600), 'hour');
  return unit(Math.floor(s / 86400), 'day');
}

/** Why a decision failed, from the HTTP status (shell ApiError carries no body code). */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 409) return 'Someone already reviewed this one, so it was left alone.';
  if (e?.status === 404) return 'This hold no longer exists.';
  if (e?.status === 502) return 'Marked released, but replaying the form failed. Check the server log.';
  if (e?.status === 403) return 'You no longer have access to the held inbox.';
  return e?.message || 'The request failed.';
}
