// Seasons endpoints (W6-07c, settings.edit; mocked in tests). Calls go through the shell's
// client `.api` (CSRF header on writes). Save always PUTs the whole list.
// GET /admin/api/seasons -> { seasons: [Season], today: "MM-DD", active: id|null }
// PUT /admin/api/seasons { seasons: [Season] } -> same; 422 { error, detail } with
//   error = overlap | contrast (+ season, variant, pair: [fg, bg]) | invalid (cap, shape).
// Season = { id, name, start: {month, day}, end, dark: {token: '#rrggbb'}, light, banner }.
export const BASE = '/admin/api/seasons';
/** lilith_skin::season caps and the closed override token set. */
export const MAX = 12;
export const BANNER_MAX = 80;
export const TOKENS = ['accent', 'on-accent', 'accent-text', 'scrim'];

const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const hex = (v) => (/^#[0-9a-f]{6}$/i.test(str(v)) ? v.toLowerCase() : '');
const day = (d) => ({ month: Number.isInteger(d?.month) ? d.month : 1, day: Number.isInteger(d?.day) ? d.day : 1 });

/** Only known tokens with a #rrggbb value survive (they become CSS in the preview). */
function overrides(o) {
  const out = {};
  for (const t of TOKENS) if (hex(o?.[t])) out[t] = hex(o[t]);
  return out;
}

export const season = (s) => ({
  id: str(s?.id),
  name: str(s?.name),
  start: day(s?.start),
  end: day(s?.end),
  dark: overrides(s?.dark),
  light: overrides(s?.light),
  banner: str(s?.banner) || null,
});

/** The shell client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.put) throw new Error('The admin connection is not ready, so seasons cannot load.');
  return api;
}

const view = (d) => ({ seasons: list(d?.seasons).map(season), active: str(d?.active) || null });

export const load = async (api) => view(await need(api).get(BASE));
export const save = async (api, seasons) => view(await need(api).put(BASE, { seasons }));
