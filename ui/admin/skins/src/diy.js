// DIY default skin (W3-07c): 2..4 seed colours -> the server's derive() preview (both modes
// at AA, with the nudge list) -> saved as the site default. Settings are revisions on the
// server (every save is a new row); writes carry CSRF through the shell's `.api` client.
// Shape: { default: {pack} | {seeds}, mode_default: dark|light|auto, user_choice: on|off }.

export const SETTINGS = '/admin/api/skin/settings';
export const DERIVE = '/admin/api/skin/derive';
export const MIN_SEEDS = 2;
export const MAX_SEEDS = 4;
export const MODES = ['dark', 'light', 'auto'];
export const FIRST_SEEDS = ['#c9a84c', '#151018'];

const HEX = /^#[0-9a-f]{6}$/;
const NAME = /^[a-z0-9-]+$/;

/** '#ABCDEF' -> '#abcdef'; anything else is null. */
export const hex = (v) => {
  const s = String(v ?? '').trim().toLowerCase();
  return HEX.test(s) ? s : null;
};

/** A clean seed list: valid hex only, at most MAX_SEEDS. */
export const cleanSeeds = (list) => (Array.isArray(list) ? list.map(hex).filter(Boolean).slice(0, MAX_SEEDS) : []);

/** Seeds to show when the panel opens: the saved DIY seeds, else the first pair. */
export function startSeeds(settings) {
  const s = cleanSeeds(settings?.default?.seeds);
  return s.length >= MIN_SEEDS ? s : [...FIRST_SEEDS];
}

/** The settings body a save sends; the current mode and switch are kept unless given. */
export function settingsBody(cur, { seeds, mode, choice } = {}) {
  const base = seeds ? { seeds: cleanSeeds(seeds) } : (cur?.default ?? { pack: 'vesper' });
  return {
    default: base,
    mode_default: MODES.includes(mode) ? mode : (cur?.mode_default ?? 'auto'),
    user_choice: choice === undefined ? (cur?.user_choice ?? 'on') : choice ? 'on' : 'off',
  };
}

/** A derive answer reduced to safe token maps + nudge text (bad entries dropped). */
export function previewOf(doc) {
  const side = (s) => ({
    tokens: Object.fromEntries(Object.entries(s?.tokens ?? {}).filter(([k, v]) => NAME.test(k) && hex(v))),
    nudges: (Array.isArray(s?.nudges) ? s.nudges : []).map(String).slice(0, 64),
  });
  return { dark: side(doc?.dark), light: side(doc?.light) };
}

/** The preview tokens as scoped rules for a constructable sheet (never a style attribute). */
export function previewSheet(p) {
  const rule = (mode) => {
    const t = Object.entries(p?.[mode]?.tokens ?? {}).filter(([k, v]) => NAME.test(k) && hex(v));
    const vars = t.map(([k, v]) => `--li-${k}:${v}`).join(';');
    const sw = t.map(([k, v]) => `.${mode} [data-t="${k}"]{background:${v}}`).join('');
    return `.${mode}{${vars}}${sw}`;
  };
  return rule('dark') + rule('light');
}

/** A failed call's readable text; a 400 means the seeds could not be solved. */
export const why = (e) =>
  e?.status === 400 ? 'Those colours could not be turned into a readable theme. Use 2 to 4 colours and try again.' : (e?.message ?? 'Request failed.');

export const loadSettings = (api) => api.get(SETTINGS);
export const derivePreview = (api, seeds) => api.post(DERIVE, { seeds: cleanSeeds(seeds) });
export const saveSettings = (api, body) => api.put(SETTINGS, body);
