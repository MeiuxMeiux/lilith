// Plain words for the seasons panel: window text, ids, and where a refusal is shown.
export const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const LEN = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]; // leap calendar, as the server

/** Days valid in a month (Feb keeps 29: it simply never matches in a common year). */
export const days = (month) => Array.from({ length: LEN[month - 1] ?? 31 }, (_, i) => i + 1);
export const md = (d) => `${MONTHS[d.month - 1] ?? '?'} ${d.day}`;
/** End before start wraps the year (Dec 20 - Jan 5). */
export const wraps = (s) => s.end.month * 100 + s.end.day < s.start.month * 100 + s.start.day;
export const span = (s) => `${md(s.start)} - ${md(s.end)}`;

/** A server-valid slug from a name, unique among `taken`. */
export function slug(name, taken) {
  const base = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 28).replace(/-+$/, '') || 'season';
  let id = base;
  for (let n = 2; taken.includes(id); n++) id = `${base}-${n}`;
  return id;
}

export const NO_ACCESS = 'No access. Your role cannot edit seasons (needs settings.edit).';

/**
 * Where and how a failed load or save is shown. `at` = overlap (next to the dates),
 * contrast (next to that variant's colours, with the failing pair), cap (next to Add),
 * invalid (next to Save), denied, or general. The server's own words are the truth.
 */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return { at: 'general', text: e.message };
  if (e?.status === 403) return { at: 'denied', text: NO_ACCESS };
  const b = e?.status === 422 ? e.body ?? {} : null;
  if (!b) return { at: 'general', text: e?.message || 'Seasons could not be saved.' };
  const text = typeof b.detail === 'string' && b.detail ? b.detail : 'The server refused this season set.';
  if (b.error === 'overlap') return { at: 'overlap', text };
  if (b.error === 'contrast') {
    const pair = Array.isArray(b.pair) ? b.pair.map(String).slice(0, 2) : [];
    return { at: 'contrast', text, season: String(b.season ?? ''), variant: String(b.variant ?? ''), pair };
  }
  if (/^at most \d+ seasons/.test(text)) return { at: 'cap', text };
  return { at: 'invalid', text };
}
