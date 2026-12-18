// The text/on-* pairs ui/kit/tokens/contrast.sh enforces, as data, plus the warnings the
// builder shows inline. AA 4.5 everywhere; AAA 7.0 for the high-contrast skin (as CI does).
import { contrast } from './color.js';

export const PAIRS = [
  ['on-bg', 'bg'], ['on-surface', 'surface'], ['text', 'bg'], ['text', 'surface'],
  ['muted', 'bg'], ['muted', 'surface'], ['accent-text', 'bg'], ['accent-text', 'surface'],
  ['on-muted', 'muted'], ['on-accent', 'accent'], ['on-danger', 'danger'], ['on-ok', 'ok'],
  ['danger', 'bg'], ['ok', 'bg'], ['text', 'scrim'],
];

export const AA = 4.5;
export const AAA = 7;

/** Minimum ratio the CI check applies to a skin with this id. */
export const minFor = (id) => (id === 'high-contrast' ? AAA : AA);

/** Every pair of one variant: {fg, bg, ratio, level: 'AAA'|'AA'|'fail', ok}. */
export function check(colors, min = AA) {
  return PAIRS.map(([fg, bg]) => {
    const ratio = contrast(colors[fg], colors[bg]);
    const level = ratio >= AAA ? 'AAA' : ratio >= AA ? 'AA' : 'fail';
    return { fg, bg, ratio: Math.round(ratio * 100) / 100, level, ok: ratio >= min };
  });
}

/** Failing pairs that involve `role` (as foreground or background). */
export const warningsFor = (results, role) => results.filter((r) => !r.ok && (r.fg === role || r.bg === role));
