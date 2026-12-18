// Tickets admin endpoints (W7-05b contract; mocked in tests). Calls go through the shell's
// client `.api` (CSRF header on writes). tickets.view for reads, tickets.triage for writes.
// GET  /admin/api/tickets?status=&kind=&q=  -> [{id, number, title, kind, status, created, comments, shots}]
// GET  /admin/api/tickets/{id} -> {ticket: {..., page_url, user_agent, reporter}, comments: [{author, body, internal, at}], shots: [{id, w, h}]}
// GET  /admin/api/tickets/{id}/shots/{shot} -> image bytes (an <img> src, never fetched here)
// POST /admin/api/tickets/{id}/status {to}; 409 bad_transition
// POST /admin/api/tickets/{id}/comments {body, internal}
// POST /admin/api/tickets/{id}/hide -> status wontfix + hidden; never deletes
// POST /admin/api/tickets/{id}/roadmap -> {item, status, public, votes, created}; 409 not_idea, 404 roadmap_off
import { allowed } from '../../shell/src/registry.js';

export const BASE = '/admin/api/tickets';
export const NAV = '/admin/api/nav';
export const TRIAGE = 'tickets.triage';
export const KINDS = ['bug', 'question', 'idea'];
export const STATUSES = ['new', 'triaged', 'in_progress', 'resolved', 'wontfix'];
// Mirror of plugins/tickets model TRANSITIONS: buttons only; the server has the last word.
export const MOVES = {
  new: ['triaged', 'in_progress', 'resolved', 'wontfix'],
  triaged: ['in_progress', 'resolved', 'wontfix'],
  in_progress: ['triaged', 'resolved', 'wontfix'],
  resolved: ['triaged'],
  wontfix: ['triaged'],
};

const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isInteger(v) && v >= 0 ? v : 0);
const list = (v) => (Array.isArray(v) ? v : []);
const one = (v, set, d) => (set.includes(v) ? v : d);
const enc = (id) => encodeURIComponent(String(id));

/** One list row; ids may be numbers or strings on the wire, kept as strings here. */
export const row = (t) => ({
  id: String(t?.id ?? ''), number: int(t?.number), title: str(t?.title), kind: one(t?.kind, KINDS, 'bug'),
  status: one(t?.status, STATUSES, 'new'), created: int(t?.created), comments: int(t?.comments), shots: int(t?.shots),
});
const comment = (c) => ({ author: str(c?.author), body: str(c?.body), internal: c?.internal === true, at: int(c?.at) });
const shot = (s) => ({ id: String(s?.id ?? ''), w: int(s?.w), h: int(s?.h) });

const pct = (v) => typeof v === 'number' && Number.isFinite(v) && v >= 0 && v <= 100;
/** The pinned spot (DS-49), or null: percents 0..100, viewport WxH, skin a pack id, else ''. */
export const anchor = (a) => (a && pct(a.x_pct) && pct(a.y_pct) ? {
  x_pct: a.x_pct, y_pct: a.y_pct, selector: str(a.selector).slice(0, 300),
  viewport: /^\d{2,5}x\d{2,5}$/.test(a.viewport) ? a.viewport : '', skin: /^[a-z0-9-]{1,40}$/.test(a.skin) ? a.skin : '',
} : null);
/** The live preview frame source: the pinned page's path on this origin, as a skin preview
 * (the one framable page form, frame-ancestors 'self'); '' without a skin or a page. */
export function frameSrc(pageUrl, skin) {
  if (!skin || !pageUrl) return '';
  let path;
  try { path = new URL(pageUrl, location.origin).pathname; } catch { return ''; }
  return path.startsWith('/') && !path.startsWith('//') && !path.startsWith('/admin') ? `${path}?skin=${encodeURIComponent(skin)}` : '';
}

/** An idea's roadmap link (DS-49/61): item id, status, public, live votes; or null. */
export const linked = (r) => (r && str(r.item) ? { item: str(r.item), status: str(r.status), public: r.public === true, votes: int(r.votes) } : null);

/** A ticket's detail: the row fields plus page_url, user_agent, reporter, hidden, comments, shots, anchor, roadmap. */
export function detail(d) {
  const t = d?.ticket ?? {};
  return {
    ...row(t), body: str(t.body), page_url: str(t.page_url), user_agent: str(t.user_agent), reporter: str(t.reporter),
    hidden: t.hidden === true, comments: list(d?.comments).map(comment), shots: list(d?.shots).map(shot),
    anchor: anchor(d?.anchor), roadmap: linked(d?.roadmap),
  };
}

/** Query string for the filter bar: only the set fields, in a fixed order. */
export function query(f = {}) {
  const p = new URLSearchParams();
  for (const k of ['status', 'kind', 'q']) if (str(f[k]).trim()) p.set(k, f[k].trim());
  const s = p.toString();
  return s ? `?${s}` : '';
}

export const shotUrl = (id, sid) => `${BASE}/${enc(id)}/shots/${enc(sid)}`;

/** The shell client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so tickets cannot load.');
  return api;
}

// Plain concat, not `${BASE}${query(f)}`: the ui_parity scanner reads a bare BASE ref as the list path.
export const tickets = async (api, f) => list(await need(api).get(BASE + query(f))).map(row);
export const open = async (api, id) => detail(await need(api).get(`${BASE}/${enc(id)}`));
export const setStatus = (api, id, to) => need(api).post(`${BASE}/${enc(id)}/status`, { to });
export const addComment = (api, id, body, internal) => need(api).post(`${BASE}/${enc(id)}/comments`, { body, internal });
export const hide = (api, id) => need(api).post(`${BASE}/${enc(id)}/hide`, {});
export const toRoadmap = (api, id) => need(api).post(`${BASE}/${enc(id)}/roadmap`, {});

/** Actions show only when the live nav perms carry tickets.triage. */
export async function canTriage(api) {
  const nav = await need(api).get(NAV).catch(() => null);
  return allowed(TRIAGE, list(nav?.perms));
}
