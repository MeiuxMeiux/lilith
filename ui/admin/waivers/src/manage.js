// Staff waiver tools over routes that already exist (plugins/waivers routes_staff.rs):
// POST /p/waivers/api/signatures/{id}/revoke { reason }  -> { ok }   (409 already revoked)
// POST /p/waivers/api/docs { slug, title, require_latest } -> { ok, id }   (409 slug taken)
// GET  /p/waivers/api/chain -> { ok, broken_seq }   (waivers.manage)
// Kid names come from the household list (household.view); without it the panel falls back
// to the signer's typed name. Search and CSV run in the browser over the rows on screen.
import { csv, href } from '../../reports/src/csv.js';

const P = '/p/waivers/api';
const HH = '/p/household/api/admin/households?q=';
const ID = /^[A-Za-z0-9_-]{1,64}$/;
const bad = (m) => Object.assign(new Error(m), { kind: 'input' });
export const REASON_MAX = 120;

/** kid id -> display name, or null when the viewer can't see families. */
export async function names(api) {
  try {
    const v = await api.get(HH);
    const m = new Map();
    for (const r of Array.isArray(v?.rows) ? v.rows : [])
      for (const k of Array.isArray(r?.kids) ? r.kids : [])
        if (ID.test(String(k?.id ?? '')) && typeof k.name === 'string') m.set(String(k.id), k.name.slice(0, 60));
    return m;
  } catch (e) {
    if (e?.status === 401 || e?.status === 403) return null;
    throw e;
  }
}

/** Rows with `who`: the kid's name when known, else the signer's typed name. */
export const named = (rows, map) => rows.map((r) => ({ ...r, who: map?.get(String(r.dependent)) || r.signer || r.dependent }));

/** Every word of `q` in the name, signer or kid id. */
export function match(rows, q) {
  const ws = String(q ?? '').toLowerCase().split(/\s+/).filter(Boolean);
  return ws.length ? rows.filter((r) => { const h = `${r.who} ${r.signer} ${r.dependent}`.toLowerCase(); return ws.every((w) => h.includes(w)); }) : rows;
}

export async function revoke(api, id, reason) {
  const r = String(reason ?? '').trim();
  if (!r) throw bad('Say why it is revoked; the reason is kept with the waiver.');
  if (r.length > REASON_MAX) throw bad(`Keep the reason under ${REASON_MAX} characters.`);
  if (!ID.test(String(id ?? ''))) throw bad('Unknown signature.');
  return api.post(`${P}/signatures/${encodeURIComponent(id)}/revoke`, { reason: r });
}

/** A slug from a title: lowercase words joined by dashes. */
export const slug = (t) => String(t ?? '').toLowerCase().normalize('NFKD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 64);

/** An empty document (no versions, no text); staff write and publish the first version. */
export async function create(api, title) {
  const t = String(title ?? '').trim();
  if (!t) throw bad('Give the waiver a title.');
  if (t.length > 160) throw bad('Keep the title under 160 characters.');
  const s = slug(t);
  if (!s) throw bad('Use letters or numbers in the title.');
  return api.post(`${P}/docs`, { slug: s, title: t, require_latest: true });
}

/** true = chain intact, false = broken, null = could not check. */
export async function chain(api) {
  try { return (await api.get(`${P}/chain`))?.ok === true; } catch { return null; }
}

const table = (rows) => ({
  cols: ['Name', 'Signer', 'Kid id', 'Version', 'Signed', 'Expires', 'Revoked'],
  rows: rows.map((r) => [r.who, r.signer, r.dependent, r.version || '', r.signed, r.expires, r.revoked ? 'yes' : 'no']),
});
export const csvText = (rows) => csv(table(rows));
export const csvHref = (rows) => href(table(rows));

export function whyManage(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 401 || e?.status === 403) return 'You need the waivers permission for this.';
  if (e?.status === 409) return e?.body?.error === 'revoked' ? 'That waiver is already revoked.' : 'A waiver with that title already exists.';
  if (e?.status === 404) return 'That waiver is no longer on file. Reload the list.';
  if (e?.status === 422) return 'The server refused that. Check the title or reason.';
  return e?.message || 'The request failed.';
}
