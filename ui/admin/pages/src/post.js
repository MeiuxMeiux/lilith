// Post fields for the pages editor (kind `post`): excerpt, cover from the media library, tags
// as chips, a schedule picked as a date plus a time, and the draft preview link. Pure helpers
// plus the calls; the component owns the state.
//
// PROPOSED route, not served yet (excerpt lives in content_settings key `summary`, cover in
// key `cover`, tags in content_tags via Discover::tag/untag):
// GET /admin/api/pages/{id}/post -> {excerpt, cover: {media, src, alt} | null, tags: [..]}
// PUT /admin/api/pages/{id}/post {excerpt?, cover?: {media, alt} | null, tags?: [..]} -> same;
//   422 bad_tag {tag} | bad_excerpt | bad_cover. The server reads width/height/srcset from
//   the media item, so the client never sends them.
import { BASE, need, previewUrl } from './api.js';

/** The longest excerpt; the same cap the site's automatic summary uses. */
export const EXCERPT_MAX = 200;
/** Tag rules match the content plugin's tag_key: 1 to 48 letters, digits, - or _. */
export const TAG_MAX = 48;
export const TAGS_MAX = 12;
const TAG = /^[\p{L}\p{N}_-]+$/u;

const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const enc = (id) => encodeURIComponent(String(id));
// One literal per call (the ui_parity scan cannot resolve a templated tail).
export const postUrl = (id) => `${BASE}/${enc(id)}/post`;
export { previewUrl };

/** True for the node kinds that get the post fields. */
export const isPost = (n) => n?.kind === 'post';

/** A cover as editor data, or null; stored and picked shapes both carry src + alt. */
export function cover(c) {
  const src = str(c?.src);
  return src ? { media: str(c?.media ?? c?.id), src, alt: str(c?.alt) } : null;
}

/** The post fields from the wire, cleaned. */
export const post = (d) => ({ excerpt: str(d?.excerpt), cover: cover(d?.cover), tags: list(d?.tags).map(str).filter(Boolean) });

/** Why a tag cannot be used, or '' when it can. */
export function tagProblem(t) {
  const n = [...t].length;
  if (!n) return 'A tag cannot be empty.';
  if (n > TAG_MAX) return `A tag can be at most ${TAG_MAX} characters.`;
  return TAG.test(t) ? '' : 'Tags use letters, numbers, - and _ only (no spaces).';
}

/**
 * Add what was typed or pasted: split on commas and whitespace, drop a leading #, skip any
 * tag already there (case-insensitive, as the site matches them). Answers {tags, error}; on
 * an error nothing is added, so the typed text stays for fixing.
 */
export function addTags(tags, raw) {
  const words = str(raw).split(/[\s,]+/).map((w) => w.replace(/^#+/, '')).filter(Boolean);
  const have = new Set(tags.map((t) => t.toLowerCase()));
  const fresh = [];
  for (const w of words) {
    const err = tagProblem(w);
    if (err) return { tags, error: `"${w}": ${err}` };
    if (!have.has(w.toLowerCase())) (have.add(w.toLowerCase()), fresh.push(w));
  }
  if (tags.length + fresh.length > TAGS_MAX) return { tags, error: `A post can carry at most ${TAGS_MAX} tags.` };
  return { tags: fresh.length ? [...tags, ...fresh] : tags, error: '' };
}

/** Tags without the one at index i (same array when i is out of range). */
export const removeTag = (tags, i) => (i >= 0 && i < tags.length ? tags.filter((_, j) => j !== i) : tags);

/** Why the excerpt cannot be saved, or ''. Empty is fine: the site then writes its own. */
export function excerptProblem(s) {
  const n = [...str(s).trim()].length;
  return n > EXCERPT_MAX ? `An excerpt can be at most ${EXCERPT_MAX} characters (now ${n}).` : '';
}

/** Why the cover cannot be saved, or ''. */
export const coverProblem = (c) => (c && !c.alt.trim() ? 'The cover needs alt text (describe it for screen readers).' : '');

/** The first picked library item as the cover (the picker answers {items: [{id, src, alt}]}). */
export const coverFromPick = (detail) => cover(list(detail?.items)[0]);

/**
 * A schedule from li-date ("YYYY-MM-DD") and li-time ("HH:MM", local time): {at_ms} or
 * {error}. It must be in the future, or publishing would happen at once.
 */
export function schedule(date, time, now = Date.now()) {
  const d = /^(\d{4})-(\d{2})-(\d{2})$/.exec(str(date));
  const t = /^(\d{2}):(\d{2})$/.exec(str(time));
  if (!d) return { error: 'Pick a day.' };
  if (!t) return { error: 'Pick a time.' };
  const [y, mo, day, h, mi] = [...d.slice(1), ...t.slice(1)].map(Number);
  const at = new Date(y, mo - 1, day, h, mi);
  if (at.getMonth() !== mo - 1 || at.getDate() !== day || h > 23 || mi > 59) return { error: 'That day or time does not exist.' };
  return at.getTime() > now ? { at_ms: at.getTime() } : { error: 'Pick a time in the future (or use Publish now).' };
}

/** Day and time strings for the pickers from a stored at_ms (local), or blanks. */
export function parts(at_ms) {
  if (!Number.isInteger(at_ms) || at_ms <= 0) return { date: '', time: '' };
  const d = new Date(at_ms);
  const p = (n) => String(n).padStart(2, '0');
  return { date: `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`, time: `${p(d.getHours())}:${p(d.getMinutes())}` };
}

/** Only the fields that changed, in wire form; {} when nothing did. */
export function diff(was, now) {
  const out = {};
  if (now.excerpt.trim() !== was.excerpt.trim()) out.excerpt = now.excerpt.trim();
  if ((now.cover?.media ?? '') !== (was.cover?.media ?? '') || (now.cover?.alt ?? '') !== (was.cover?.alt ?? '')) {
    out.cover = now.cover ? { media: now.cover.media, alt: now.cover.alt.trim() } : null;
  }
  if (now.tags.join('\n') !== was.tags.join('\n')) out.tags = [...now.tags];
  return out;
}

/** Save blockers for the post fields, in display order. */
export const problems = (p) => [excerptProblem(p.excerpt), coverProblem(p.cover)].filter(Boolean);

export const load = async (api, id) => post(await need(api).get(`${BASE}/${enc(id)}/post`));
export const store = async (api, id, patch) => post(await need(api).put(`${BASE}/${enc(id)}/post`, patch));

const REFUSED = { bad_excerpt: `The excerpt is too long (at most ${EXCERPT_MAX} characters).`, bad_cover: 'That cover is not an image in the library any more. Choose another.' };
/** The server's refusal of a post save in words, or null to fall back to the shared ones. */
export function refused(e) {
  const b = e?.body ?? {};
  if (b.error === 'bad_tag') return `"${str(b.tag)}" cannot be a tag. ${tagProblem(str(b.tag)) || 'Try another word.'}`;
  return REFUSED[b.error] ?? null;
}
