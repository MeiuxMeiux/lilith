// W4-10b palette search over GET /admin/api/search?q= (W4-10). Nav entries stay instant and
// local; below MIN chars nothing is fetched. A query waits DELAY ms (debounce), a newer one
// aborts the stale request, so at most one is in flight. 403 (no searchable kinds) hides the
// group silently; any other failure is one quiet line. Hits are plain text (title, snippet)
// rendered by the palette as text, and open only http(s) URLs.
import { client } from './api.js';

export const MIN = 2;
export const DELAY = 200;
export const MAX = 200;
export const PATH = '/admin/api/search';
export const QUIET = 'Search is unavailable right now.';
export const IDLE = Object.freeze({ hits: [], error: '' });

/** Palette rows for a search response: [{ value, title, snippet }]. */
export const rows = (r) =>
  (Array.isArray(r?.hits) ? r.hits : []).map((h) => ({
    value: `url:${h.url ?? ''}`,
    title: String(h.title || h.url || ''),
    snippet: String(h.snippet ?? ''),
  }));

/** `url` as an absolute http(s) URL, or '' (never javascript:, data: and the like). */
export function safe(url, base = location.href) {
  try {
    const u = new URL(url, base);
    return u.protocol === 'http:' || u.protocol === 'https:' ? u.href : '';
  } catch {
    return '';
  }
}

/** A searcher calling `onState({ hits, error })`; `o.json(url, init)` and `o.delay` are injectable. */
export function searcher(onState, o = {}) {
  const json = o.json ?? client().json;
  const delay = o.delay ?? DELAY;
  let timer = 0, ctl = null, last = '';
  const cancel = () => (clearTimeout(timer), ctl?.abort(), (ctl = null));

  function query(text) {
    const q = [...String(text ?? '').trim()].slice(0, MAX).join('');
    if (q === last) return;
    (last = q), cancel();
    if ([...q].length < MIN) return onState(IDLE);
    timer = setTimeout(async () => {
      const c = (ctl = new AbortController());
      try {
        const r = await json(`${PATH}?q=${encodeURIComponent(q)}`, { signal: c.signal });
        if (ctl === c) onState({ hits: rows(r), error: '' });
      } catch (e) {
        if (ctl === c && e?.name !== 'AbortError') onState(e?.status === 403 ? IDLE : { hits: [], error: QUIET });
      } finally {
        if (ctl === c) ctl = null;
      }
    }, delay);
  }
  const stop = () => (cancel(), (last = ''), onState(IDLE));
  return { query, stop, busy: () => ctl !== null };
}
