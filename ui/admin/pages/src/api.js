// Pages endpoints (W7-04a; mocked in tests). Calls go through the shell's client `.api`
// (CSRF header on writes). content.edit for every read and write, content.publish for status.
// GET  /admin/api/pages?parent=<id|''>   -> [{id, slug, title, status, children: n}]
// GET  /admin/api/pages/{id}             -> {node: {id, parent, kind, slug, title, status, publish_at..}, rev, blocks}
// POST /admin/api/pages {parent, slug, title} -> 201 node (draft); 409 slug_taken; 422 bad_slug | bad_title
// PUT  /admin/api/pages/{id}/meta {slug?, title?} -> node; 409 slug_taken; 422 bad_slug | bad_title | empty
// PUT  /admin/api/pages/{id}/blocks {base_rev, blocks} -> {rev}; 409 {error: stale, current};
//   422 {error: bad_block, index, reason: malformed|unrenderable} | too_many_blocks; 413 too_large
// POST /admin/api/pages/{id}/status {to: draft|published|scheduled (+ at_ms)|archived}; 409 bad_transition
// GET  /admin/api/pages/{id}/history -> {revs: [{rev, author, restored_from, created_at, blocks}]} newest first
// POST /admin/api/pages/{id}/restore {rev} -> {rev, restored_from}
// GET  /admin/api/pages/{id}/preview     -> text/html (the sandboxed iframe's src, never fetched here)
import { allowed } from '../../shell/src/registry.js';

export const BASE = '/admin/api/pages';
export const NAV = '/admin/api/nav';
export const PUBLISH = 'content.publish';
export const STATUSES = ['draft', 'published', 'scheduled', 'archived'];

const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isInteger(v) && v >= 0 ? v : 0);
const list = (v) => (Array.isArray(v) ? v : []);
const status = (v) => (STATUSES.includes(v) ? v : 'draft');
const enc = (id) => encodeURIComponent(String(id));
// Each route is one literal per call (the ui_parity scan cannot resolve a templated tail).
export const previewUrl = (id) => `${BASE}/${enc(id)}/preview`;

/** One tree row; ids may be numbers or strings on the wire, kept as strings here. */
export const node = (n) => ({ id: String(n?.id ?? ''), slug: str(n?.slug), title: str(n?.title), status: status(n?.status), children: int(n?.children) });

/** A page: the node fields (+ publish_at) and its latest {rev, blocks}. */
export function page(d) {
  const n = d?.node ?? d;
  return { ...node(n), kind: str(n?.kind), publish_at: int(n?.publish_at), rev: int(d?.rev), blocks: list(d?.blocks) };
}

/** A history entry (append-only revisions; restore makes a new one). */
const entry = (r) => ({ rev: int(r?.rev), at_ms: int(r?.created_at), by: str(r?.author), from: int(r?.restored_from) });

/** The shell client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.put || !api?.post) throw new Error('The admin connection is not ready, so pages cannot load.');
  return api;
}

export const children = async (api, parent = '') => list(await need(api).get(`${BASE}?parent=${enc(parent)}`)).map(node);
export const open = async (api, id) => page(await need(api).get(`${BASE}/${enc(id)}`));
export async function history(api, id) {
  const d = await need(api).get(`${BASE}/${enc(id)}/history`);
  return list(d?.revs).map(entry).sort((a, b) => b.rev - a.rev);
}
/** Create a draft page (or post: kind 'post') under `parent` ('' = top level); answers the new tree row. */
export async function create(api, parent, slug, title, kind = 'page') {
  const body = kind === 'post' ? { parent, slug, title, kind } : { parent, slug, title };
  return node({ ...(await need(api).post(BASE, body)), children: 0 });
}
/** Rename: only the changed fields are sent; answers the updated node. */
export const meta = async (api, id, patch) => node(await need(api).put(`${BASE}/${enc(id)}/meta`, patch));
/** Save answers the new rev; the caller keeps its blocks. */
export const save = async (api, id, base_rev, blocks) => int((await need(api).put(`${BASE}/${enc(id)}/blocks`, { base_rev, blocks }))?.rev);
export const restore = (api, id, rev) => need(api).post(`${BASE}/${enc(id)}/restore`, { rev });
export function setStatus(api, id, to, at_ms) {
  return need(api).post(`${BASE}/${enc(id)}/status`, to === 'scheduled' ? { to, at_ms } : { to });
}

/** Status buttons show only when the live nav perms carry content.publish. */
export async function canPublish(api) {
  const nav = await need(api).get(NAV).catch(() => null);
  return allowed(PUBLISH, list(nav?.perms));
}
