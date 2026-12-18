// Community moderation endpoints (W4-04d, plugins/community modweb; mocked in tests). Every
// call goes through the shell's client `.api` (CSRF header on POST/PUT). Actions answer 204,
// a rejected reason or field 422. Nothing is deleted: hide keeps the row.
// GET  /p/community/mod/queue  -> { items: [{comment, node, author, held, open_flags, reasons, excerpt}] }
// GET  /p/community/mod/rules  -> { new_days, links, max_mentions }  (moderators)
// PUT  /p/community/mod/rules  same body  (also needs community.rules: admin)
// POST /p/community/mod/comments/{id}/approve|hide  {reason}
// POST /p/community/mod/members/{id}/ban|shadow {reason, until?}, unban|unshadow {reason}
// `excerpt` is the body as plain text (server-folded, <=200 chars, "" when the body has no
// text); it is user input, always rendered as text, never markup.
import { allowed } from '../../shell/src/registry.js';

export const QUEUE = '/p/community/mod/queue';
export const RULES = '/p/community/mod/rules';
export const NAV = '/admin/api/nav';
export const RULES_PERM = 'community.rules';
export const DAY_MS = 86_400_000;
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);

/** Plain text, whitespace folded, cut to `n` code points (never mid-character) with an ellipsis. */
export function excerpt(v, n = 200) {
  const t = Array.from(str(v).replace(/\s+/g, ' ').trim());
  return t.length > n ? `${t.slice(0, n - 1).join('').trimEnd()}…` : t.join('');
}

/** One queue entry, shape-checked. */
export function item(v) {
  return {
    id: str(v?.comment),
    node: str(v?.node),
    author: str(v?.author),
    held: v?.held === true,
    flags: int(v?.open_flags),
    reasons: (Array.isArray(v?.reasons) ? v.reasons : []).filter((r) => typeof r === 'string'),
    excerpt: excerpt(v?.excerpt),
  };
}

export async function queue(api) {
  const v = await api.get(QUEUE);
  return (Array.isArray(v?.items) ? v.items : []).map(item).filter((i) => i.id);
}

/** approve | hide one comment (one literal route each, for the ui_parity scan). */
export function decide(api, id, act, reason) {
  const e = encodeURIComponent(id);
  if (act === 'approve') return api.post(`/p/community/mod/comments/${e}/approve`, { reason });
  if (act === 'hide') return api.post(`/p/community/mod/comments/${e}/hide`, { reason });
  throw new Error(`unknown action ${act}`);
}

/** ban | shadow (optional expiry in days from `now`), unban | unshadow one member. */
export function sanction(api, id, act, reason, days = 0, now = Date.now()) {
  const e = encodeURIComponent(id);
  const timed = days > 0 ? { reason, until: now + Math.round(days * DAY_MS) } : { reason };
  if (act === 'ban') return api.post(`/p/community/mod/members/${e}/ban`, timed);
  if (act === 'shadow') return api.post(`/p/community/mod/members/${e}/shadow`, timed);
  if (act === 'unban') return api.post(`/p/community/mod/members/${e}/unban`, { reason });
  if (act === 'unshadow') return api.post(`/p/community/mod/members/${e}/unshadow`, { reason });
  throw new Error(`unknown action ${act}`);
}

/** Hold rules, shape-checked. */
export function rules(v) {
  return { new_days: int(v?.new_days), links: v?.links === true, max_mentions: int(v?.max_mentions) };
}

/** The rules form shows only to holders of community.rules (live perms from the nav) whose
 * GET rules also answers; anything else (403 included) hides it. */
export async function loadRules(api) {
  const nav = await api.get(NAV).catch(() => null);
  if (!allowed(RULES_PERM, Array.isArray(nav?.perms) ? nav.perms : [])) return null;
  const v = await api.get(RULES).catch(() => null);
  return v ? rules(v) : null;
}

export const saveRules = (api, r) => api.put(RULES, rules(r));

/** Why a call failed, from the HTTP status (shell ApiError carries no body code). */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 422) return 'The server refused that: give a reason (and check the fields).';
  if (e?.status === 403) return 'Read-only: your role can no longer do this.';
  if (e?.status === 404) return 'Not found: it may already be gone, or Community is off.';
  return e?.message || 'The request failed.';
}
