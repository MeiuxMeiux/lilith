// Palette from one seed color: both variants (dark and light) of the 16 color roles the
// skin loader requires. Every text/on-* role is walked until it passes `min` against its
// backgrounds, so a generated palette always passes contrast.sh. Hand-set roles override.
import { contrast, ensure, fromHsl, hex, toHsl } from './color.js';

export const ROLES = [
  'bg', 'on-bg', 'surface', 'on-surface', 'text', 'muted', 'on-muted', 'accent', 'on-accent',
  'accent-text', 'danger', 'on-danger', 'ok', 'on-ok', 'border', 'scrim',
];
export const VARIANTS = ['dark', 'light'];

const DANGER_HUE = 355;
const OK_HUE = 150;

/** The better-contrasting of two candidates on `bg`, then forced to `min`. */
const on = (bg, a, b, min) => ensure(contrast(a, bg) >= contrast(b, bg) ? a : b, [bg], min);

function dark(h, s, seed, min) {
  const t = Math.min(s, 0.35);
  const bg = fromHsl(h, t, 0.08);
  const surface = fromHsl(h, t, 0.13);
  const muted = ensure(fromHsl(h, 0.15, 0.7), [bg, surface], min);
  const text0 = ensure(fromHsl(h, 0.3, 0.94), [bg, surface], min);
  // The seed stays as-is unless no text color could sit on it (mid tones under AAA).
  const accent = Math.max(contrast(seed, bg), contrast(seed, text0)) >= min ? seed : ensure(seed, [bg], min);
  const danger = ensure(fromHsl(DANGER_HUE, 0.9, 0.7), [bg], min);
  const ok = ensure(fromHsl(OK_HUE, 0.55, 0.6), [bg], min);
  const text = text0;
  return {
    bg, 'on-bg': text, surface, 'on-surface': text, text, muted,
    'on-muted': on(muted, bg, text, min), accent, 'on-accent': on(accent, bg, text, min),
    'accent-text': ensure(accent, [bg, surface], min), danger, 'on-danger': on(danger, bg, text, min),
    ok, 'on-ok': on(ok, bg, text, min), border: fromHsl(h, t, 0.28),
    scrim: ensure(fromHsl(h, t, 0.05), [text], min),
  };
}

function light(h, s, seed, min) {
  const bg = fromHsl(h, Math.min(s, 0.4), 0.98);
  const surface = '#ffffff';
  const text = ensure(fromHsl(h, 0.4, 0.14), [bg, surface], min);
  const muted = ensure(fromHsl(h, 0.15, 0.4), [bg, surface], min);
  const accent = ensure(seed, [surface], min);
  const danger = ensure(fromHsl(DANGER_HUE, 0.75, 0.42), [bg], min);
  const ok = ensure(fromHsl(OK_HUE, 0.65, 0.3), [bg], min);
  return {
    bg, 'on-bg': text, surface, 'on-surface': text, text, muted,
    'on-muted': on(muted, surface, text, min), accent, 'on-accent': on(accent, surface, text, min),
    'accent-text': ensure(accent, [bg, surface], min), danger, 'on-danger': on(danger, surface, text, min),
    ok, 'on-ok': on(ok, surface, text, min), border: fromHsl(h, Math.min(s, 0.3), 0.86),
    scrim: ensure(fromHsl(h, Math.min(s, 0.4), 0.995), [text], min),
  };
}

/** {dark: {role: '#rrggbb'}, light: {...}} from a seed; `min` is the contrast floor. */
export function generate(seed, min = 4.5) {
  const c = hex(seed) || '#808080';
  const [h, s] = toHsl(c);
  return { dark: dark(h, s, c, min), light: light(h, s, c, min) };
}

/** Generated palette with the hand-set roles of `locked` ({variant: {role: hex}}) on top. */
export function resolve(seed, locked = {}, min = 4.5) {
  const g = generate(seed, min);
  for (const v of VARIANTS) Object.assign(g[v], locked[v] ?? {});
  return g;
}
