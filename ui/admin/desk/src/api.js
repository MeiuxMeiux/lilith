// Editorial desk endpoints (W4-09b/c, plugins/desk web.rs + web_act.rs; mocked in tests).
// Every call goes through the shell client `.api` (CSRF header on POST). Errors are
// `{error}` JSON kept on ApiError.body: a lock conflict (409) names holder + expires_at,
// a failed publish checklist (422) lists `checks`. Nothing is deleted: rejected is a state.
// GET  /p/desk/stories?state=..          -> [{id, kind, state, headline, author, updated_at, lock}]
// GET  /p/desk/stories/{id}              -> story + lock ({holder, expires_at} | null)
// GET  /p/desk/stories/{id}/checklist    -> [{id, ok, blocking, detail}]   (desk.review)
// POST /p/desk/stories {kind, headline}; /stories/{id}/edit {headline?, byline?, splash?, body?}
// POST /p/desk/stories/{id}/act/{action} {note?}; /stories/{id}/lock | /unlock
// POST /p/desk/stories/{id}/links {ttl_ms?} -> {link: {id, story_id, expires_at}, token}
// POST /p/desk/links/{id}/rotate (-> new minted) | /revoke
// Headlines and bodies are member input: always rendered as text, never markup.
import { allowed } from '../../shell/src/registry.js';

export const STORIES = '/p/desk/stories';
export const NAV = '/admin/api/nav';
export const DRAFT = '/p/desk/draft/';
export const STATES = ['pitch', 'accepted', 'draft', 'pending', 'published', 'rejected'];
export const KINDS = ['news', 'feature', 'column', 'opinion', 'guide'];
export const REVIEW = 'desk.review';

/** The state machine as data: mirrors TRANSITIONS in plugins/desk/src/model.rs
 * (action, from, to, perm). Buttons come from here, never from a role name. */
export const FLOW = [
  ['accept', 'pitch', 'accepted', 'desk.accept'],
  ['start', 'accepted', 'draft', 'desk.write'],
  ['submit', 'draft', 'pending', 'desk.write'],
  ['return', 'pending', 'draft', 'desk.review'],
  ['publish', 'pending', 'published', 'desk.publish'],
  ['reject', 'pitch', 'rejected', 'desk.reject'],
  ['reject', 'accepted', 'rejected', 'desk.reject'],
  ['reject', 'draft', 'rejected', 'desk.reject'],
  ['reject', 'pending', 'rejected', 'desk.reject'],
];
export const VERB = { accept: 'Accept', start: 'Start draft', submit: 'Submit for review', return: 'Return to draft', publish: 'Publish', reject: 'Reject' };

/** Legal moves out of `state` the caller may make (`perms` null = unknown: show all legal). */
export function moves(state, perms) {
  return FLOW.filter(([, from, , perm]) => from === state && (perms === null || allowed(perm, perms))).map(([a, , to]) => ({ action: a, to }));
}

const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);
const pick = (v, list, d) => (list.includes(v) ? v : d);
export const lock = (v) => (v && typeof v.holder === 'string' && v.holder ? { holder: v.holder, expires_at: int(v.expires_at) } : null);

/** One story (list row or full), shape-checked. */
export function story(v) {
  return {
    id: str(v?.id),
    kind: pick(v?.kind, KINDS, 'news'),
    state: pick(v?.state, STATES, 'pitch'),
    origin: str(v?.origin) || 'human',
    headline: str(v?.headline),
    byline: str(v?.byline),
    splash: str(v?.splash),
    body: Array.isArray(v?.body) ? v.body : [],
    author: str(v?.author),
    updated_at: int(v?.updated_at),
    lock: lock(v?.lock),
  };
}

export async function list(api, state) {
  const v = await api.get(`${STORIES}?state=${encodeURIComponent(state)}`);
  return (Array.isArray(v) ? v : []).map(story).filter((s) => s.id);
}

export const one = async (api, id) => story(await api.get(`${STORIES}/${encodeURIComponent(id)}`));

export async function checklist(api, id) {
  const v = await api.get(`${STORIES}/${encodeURIComponent(id)}/checklist`);
  return (Array.isArray(v) ? v : []).map((c) => ({ id: str(c?.id), ok: c?.ok === true, blocking: c?.blocking !== false, detail: str(c?.detail) }));
}

export const pitch = async (api, kind, headline) => story(await api.post(STORIES, { kind, headline }));
export const edit = async (api, id, fields) => story(await api.post(`${STORIES}/${encodeURIComponent(id)}/edit`, fields));

/** One flow move; the action must be in FLOW. */
export async function act(api, id, action, note = '') {
  if (!FLOW.some((f) => f[0] === action)) throw new Error(`unknown action ${action}`);
  return story(await api.post(`${STORIES}/${encodeURIComponent(id)}/act/${action}`, { note }));
}

export const takeLock = async (api, id) => lock(await api.post(`${STORIES}/${encodeURIComponent(id)}/lock`, {}));
export const unlock = (api, id) => api.post(`${STORIES}/${encodeURIComponent(id)}/unlock`, {});

const minted = (v) => ({ id: str(v?.link?.id), expires_at: int(v?.link?.expires_at), token: str(v?.token) });
export const mint = async (api, id) => minted(await api.post(`${STORIES}/${encodeURIComponent(id)}/links`, {}));

/** rotate (-> the replacement link) | revoke (-> null) a draft link. */
export async function linkOp(api, id, op) {
  const e = encodeURIComponent(id);
  if (op === 'rotate') return minted(await api.post(`/p/desk/links/${e}/rotate`, {}));
  if (op === 'revoke') return void (await api.post(`/p/desk/links/${e}/revoke`, {}));
  throw new Error(`unknown link op ${op}`);
}

/** The shareable read-only URL of a draft token. */
export const draftUrl = (token, origin = globalThis.location?.origin ?? '') => `${origin}${DRAFT}${token}`;

/** The caller's member id and live perms (null perms when the nav cannot be read). */
export async function whoami(api) {
  const v = await api.get(NAV).catch(() => null);
  return { me: str(v?.user), perms: Array.isArray(v?.perms) ? v.perms : null };
}

export const when = (ms) => (ms ? new Date(ms).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' }) : '');

/** Why a call failed, in plain words (server details are text, never markup). */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  const b = e?.body ?? {};
  if (e?.status === 409 && b.holder) return `Locked by ${b.holder} until ${when(b.expires_at)}. Try again after they release it.`;
  if (e?.status === 409) return 'That move does not fit the story\'s current status (someone may have moved it). Refresh and try again.';
  if (e?.status === 422 && Array.isArray(b.checks)) return `Publish blocked by the checklist: ${b.checks.map((c) => c?.detail || c?.id).join('; ')}.`;
  if (e?.status === 422) return `The server refused that: ${str(b.error) || 'check the fields'}.`;
  if (e?.status === 403) return 'Your role cannot do this. Ask an editor or admin.';
  if (e?.status === 404) return 'Not found: the story may be gone, or the desk is off.';
  return e?.message || 'The request failed.';
}
