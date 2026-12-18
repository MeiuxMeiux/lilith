// Plain words for the pages panel: status chips, dates, and where a refusal is shown.
export const LABEL = { draft: 'Draft', published: 'Published', scheduled: 'Scheduled', archived: 'Archived' };
export const NO_ACCESS = 'No access. Your role cannot view pages (needs content.edit).';
export const STALE = 'This page changed elsewhere since you opened it. Reload to see the latest version; your edits here are not merged.';

const two = (n) => String(n).padStart(2, '0');
/** "2026-11-21 14:05" in local time ('' for 0). */
export function when(ms) {
  if (!ms) return '';
  const d = new Date(ms);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}
/** Parse "YYYY-MM-DD HH:MM" (local time) to ms, or null. */
export function parseWhen(s) {
  const m = /^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})$/.exec(String(s ?? '').trim());
  if (!m) return null;
  const [y, mo, d, h, mi] = m.slice(1).map(Number);
  const t = new Date(y, mo - 1, d, h, mi);
  return t.getMonth() === mo - 1 && t.getDate() === d && h < 24 && mi < 60 ? t.getTime() : null;
}

const REASON = {
  malformed: 'This block is not in a shape the site understands. Check its fields.',
  unrenderable: 'The site cannot render this block (for example a refused link or an over-long list).',
};
const CODE = {
  too_many_blocks: 'A page holds at most 200 blocks. Remove some, or split the page.',
  too_large: 'This page is over 256 KB. Shorten it, or split it into two pages.',
  bad_at: 'Pick a time in the future.',
  bad_status: 'That status is not known.',
  bad_body: 'The server could not read this change.',
  slug_taken: 'Another page here already uses this slug. Pick a different one.',
  bad_slug: 'A slug uses letters, numbers, - and _ only (up to 96).',
  bad_title: 'A title is 1 to 200 characters.',
  empty: 'Nothing changed.',
  unknown_page: 'Not found: the page may have moved.',
};

/** Client-side slug check (one address part): '' when fine; the server still has the last word. */
export function slugProblem(s) {
  const v = String(s ?? '');
  if (!v) return 'A slug is required, for example team.';
  if (v.includes('/')) return 'A slug cannot contain /. It is one part of the address, for example team.';
  if (/\s/.test(v)) return 'A slug cannot contain spaces. Use - instead, for example night-radio.';
  return [...v].length > 96 ? 'A slug is at most 96 characters.' : '';
}
/** Which form field a refusal belongs on (slug or title), or '' for the general line. */
export const fieldOf = (e) => ({ slug_taken: 'slug', bad_slug: 'slug', bad_title: 'title' })[e?.body?.error] ?? '';

/**
 * Where a failed call is shown: stale (409 stale, reload offered), block (422 bad_block
 * {index, reason}, on that block), denied (403), or general (server code in plain words).
 */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return { at: 'general', text: e.message };
  if (e?.status === 403) return { at: 'denied', text: 'No access. Your role cannot do this.' };
  const b = e?.body ?? {};
  if (e?.status === 409 && b.error === 'stale') return { at: 'stale', text: STALE };
  if (b.error === 'bad_block' && Number.isInteger(b.index)) return { at: 'block', index: b.index, text: REASON[b.reason] ?? 'The site cannot use this block.' };
  if (b.error === 'bad_transition') return { at: 'general', text: `A ${b.from ?? 'page'} page cannot move to ${b.to ?? 'that status'} directly.` };
  if (CODE[b.error]) return { at: 'general', text: CODE[b.error] };
  if (e?.status === 413) return { at: 'general', text: CODE.too_large };
  return { at: 'general', text: e?.message || 'The request failed.' };
}
