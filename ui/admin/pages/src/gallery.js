// Gallery block (content's `{kind: 'gallery', images: [{src, alt}]}`) as editor data, plus
// the reorder used by both drag and keyboard. Pure: the editor owns the state.
import { preview } from '../../media/src/library.js';

const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);

/** The images of a stored gallery block, each {src, alt}. */
export const images = (b) => list(b?.images).map((i) => ({ src: str(i?.src), alt: str(i?.alt) }));
/** A gallery block with these images (other keys of the stored block kept). */
export const gallery = (b, imgs) => ({ ...b, kind: 'gallery', images: imgs.map((i) => ({ src: i.src, alt: i.alt })) });
export const BLANK = { kind: 'gallery', images: [] };

/** Move item `from` to index `to` (drag drop or keyboard); same array when nothing moves. */
export function reorder(xs, from, to) {
  if (from === to || from < 0 || to < 0 || from >= xs.length || to >= xs.length) return xs;
  const next = [...xs];
  const [it] = next.splice(from, 1);
  next.splice(to, 0, it);
  return next;
}

/** Picked library items appended, skipping any src already in the gallery. */
export function add(imgs, picked) {
  const have = new Set(imgs.map((i) => i.src));
  return [...imgs, ...picked.filter((p) => p.src && !have.has(p.src)).map((p) => ({ src: p.src, alt: str(p.alt) }))];
}

/** Save blockers for one gallery block: empty, or an image without alt text. */
export function problems(b) {
  const imgs = images(b);
  if (!imgs.length) return ['A gallery needs at least one image (Add images).'];
  const n = imgs.findIndex((i) => !i.alt.trim());
  return n < 0 ? [] : [`Gallery image ${n + 1} needs alt text (describe it for screen readers).`];
}

/** A library id from a stored src (/p/media/{id}/{variant}), or ''. */
export const mediaId = (src) => /^\/p\/media\/([^/]+)\/[^/]+$/.exec(str(src))?.[1] ?? '';
/** This session's local preview for a stored src (the public route serves published only). */
export const thumb = (src) => preview(decodeURIComponent(mediaId(src)));
