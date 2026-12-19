// Pure helpers for the library: to-do badges, crop previews, local previews, sort + filter.
import { staffSrc } from './api.js';

/** What an item still needs before it is good to publish: ['alt', 'licence'] subset. */
export function todo(i) {
  const out = [];
  if (i?.kind === 'image' && !i.meta?.alt?.trim()) out.push('alt');
  if (!i?.meta?.licence?.trim()) out.push('licence');
  return out;
}
export const TODO = { alt: 'Needs alt text', licence: 'Needs a licence' };
export const CONSENT = { owner_supplied: 'Supplied by the owner', owner_ok: 'Owner approved', ours: 'Made by our team', generated: 'Machine generated' };

/** Crop previews: the frames a page shows this image in (phone portrait, desktop wide). */
export const RATIOS = [
  { key: 'phone', label: 'Phone 4:5', w: 4, h: 5 },
  { key: 'desktop', label: 'Desktop 16:9', w: 16, h: 9 },
];
/** object-position for a focal point (fractions 0..1), as percentages. */
export const position = (x, y) => `${Math.round(x * 100)}% ${Math.round(y * 100)}%`;

/** This session's local previews (object URLs of dropped files), shared with the picker. */
const local = new Map();
export const remember = (id, file) => {
  if (!id || !file || !globalThis.URL?.createObjectURL) return;
  local.set(id, URL.createObjectURL(file));
};
export const preview = (id) => local.get(id) ?? '';
/** What an image shows: this session's local preview, else the staff preview (any upload, published or not). */
const shownAt = (v) => (i) => preview(i?.id) || (i?.kind === 'image' && i?.id ? staffSrc(i.id, v) : '');
export const tile = shownAt('small');
export const crop = shownAt('large');

/** Newest first; `q` matches alt, credit, licence or mime. */
export function shown(list, q = '') {
  const n = q.trim().toLowerCase();
  const hit = (i) => !n || [i.meta.alt, i.meta.credit, i.meta.licence, i.mime].some((s) => s.toLowerCase().includes(n));
  return list.filter(hit).sort((a, b) => b.created_at - a.created_at);
}

/** Human size: 1.2 MB, 340 kB, 900 B. */
export function size(b) {
  if (b >= 1e6) return `${(b / 1e6).toFixed(1)} MB`;
  if (b >= 1e3) return `${Math.round(b / 1e3)} kB`;
  return `${b} B`;
}

/** Why an item cannot be retired yet: the published pages that show it. */
export const inUse = (pages) => `Still shown on ${(Array.isArray(pages) && pages.length ? pages : ['a published page']).join(', ')}. Take it off first.`;

/** Plain-language reason for a failed call. */
export function why(e) {
  const code = e?.body?.error ?? e?.code ?? '';
  if (e?.status === 413 || code === 'too_large') return 'That file is too large for the library.';
  if (e?.status === 403) return 'Your role cannot do that here.';
  if (code === 'in_use') return inUse(e?.body?.pages);
  if (code === 'refused') return 'The library refused that file (a generated image of a person is never allowed).';
  if (e?.status === 422) return `The library refused that file (${code || 'not allowed'}).`;
  return e?.message || 'Something went wrong. Try again.';
}
