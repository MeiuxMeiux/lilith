// Media endpoints (plugins/media/src/routes.rs; mocked in tests). Calls go through the shell's
// client (CSRF header on writes). media.upload reads + uploads, media.manage edits meta.
// GET  /p/media/items            -> {items: [Item]}
// GET  /p/media/items/{id}       -> {item, variants: [{name, mime, width, height}], uses: [{owner, published}]}
// POST /p/media/upload?<meta>    raw body (the file) -> 201 {id}; 413 too_large; 422 {error}
// POST /p/media/items/{id}/meta  Meta JSON -> 204
// GET  /p/media/{id}/{variant}   public bytes, only once a published page uses the item
// GET  /p/media/items/{id}/preview/{name|small|large}  staff bytes of any live item (private, no-store)
// media.manage: GET /p/media/retired -> {items}; POST /p/media/items/{id}/retire -> 204, 409 {error: 'in_use', pages};
// POST /p/media/items/{id}/restore -> 204; POST /p/media/retire {ids} -> {retired: [id], in_use: [{id, pages}], missing: [id]}
export const BASE = '/p/media';
export const CONSENTS = ['owner_supplied', 'owner_ok', 'ours', 'generated'];

const str = (v) => (typeof v === 'string' ? v : '');
const num = (v) => (Number.isFinite(v) ? v : 0);
const list = (v) => (Array.isArray(v) ? v : []);
const frac = (v) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0.5);
const enc = (id) => encodeURIComponent(String(id));
/** Staff preview URL: `small` = grid tile, `large` = crop preview, or a stored variant name. */
export const staffSrc = (id, v) => `${BASE}/items/${enc(id)}/preview/${enc(v)}`;

/** Editable metadata, the shape the meta POST takes. */
export function meta(m) {
  return {
    alt: str(m?.alt), credit: str(m?.credit), licence: str(m?.licence), source_url: str(m?.source_url),
    consent: CONSENTS.includes(m?.consent) ? m.consent : 'owner_supplied',
    has_person: m?.has_person === true, focal_x: frac(m?.focal_x), focal_y: frac(m?.focal_y),
  };
}

/** One library item as the panel keeps it. */
export const item = (i) => ({
  id: String(i?.id ?? ''), kind: str(i?.kind), mime: str(i?.mime), bytes: num(i?.bytes),
  width: num(i?.width), height: num(i?.height), colour: str(i?.colour), created_at: num(i?.created_at), meta: meta(i?.meta),
});

const variant = (v) => ({ name: str(v?.name), mime: str(v?.mime), width: num(v?.width), height: num(v?.height) });
const use = (u) => ({ owner: str(u?.owner), published: u?.published === true });

/** The client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.post || !api?.json) throw new Error('The admin connection is not ready, so media cannot load.');
  return api;
}

export const items = async (api) => list((await need(api).get(`${BASE}/items`))?.items).map(item);
export async function detail(api, id) {
  const d = await need(api).get(`${BASE}/items/${enc(id)}`);
  return { item: item(d?.item), variants: list(d?.variants).map(variant), uses: list(d?.uses).map(use) };
}
export const retired = async (api) => list((await need(api).get(`${BASE}/retired`))?.items).map(item);
export const retire = (api, id) => need(api).post(`${BASE}/items/${enc(id)}/retire`, {});
export const restore = (api, id) => need(api).post(`${BASE}/items/${enc(id)}/restore`, {});
/** Retire many; items a published page uses come back with the page names, never half-done. */
export async function retireMany(api, ids) {
  const r = await need(api).post(`${BASE}/retire`, { ids: ids.map(String) });
  const pages = (u) => ({ id: String(u?.id ?? ''), pages: list(u?.pages).map(String) });
  return { retired: list(r?.retired).map(String), in_use: list(r?.in_use).map(pages), missing: list(r?.missing).map(String) };
}
export const setMeta = (api, id, m) => need(api).post(`${BASE}/items/${enc(id)}/meta`, meta(m));

/** Upload one file (raw body, metadata in the query); answers the new id. */
export async function upload(api, file, m = {}) {
  const q = new URLSearchParams(Object.entries(meta(m)).map(([k, v]) => [k, String(v)]));
  const init = { method: 'POST', headers: { 'content-type': file?.type || 'application/octet-stream' }, body: file };
  return String((await need(api).json(`${BASE}/upload?${q}`, init))?.id ?? '');
}

/** The public URL of a variant (the stored src a block keeps). */
export const src = (id, name) => `${BASE}/${enc(id)}/${enc(name)}`;

/** The variant a block should point at: the widest non-WebP raster up to 1440 px, else orig. */
export function best(variants) {
  const raster = variants.filter((v) => v.name && !v.mime.endsWith('webp'));
  const fit = raster.filter((v) => v.width <= 1440).sort((a, b) => b.width - a.width);
  return (fit[0] ?? raster.find((v) => v.name.startsWith('orig')) ?? variants[0])?.name ?? '';
}
