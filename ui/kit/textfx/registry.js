// li-textfx registry: an effect is a pure fn (glyphs, t, ctx) -> glyphs over draw ops.
// frame(text, effect, t, seed) chains effects joined by '+'; unknown names are skipped,
// none known = plain text. t >= 1 is always the plain final text. New effects are drop-ins:
// define('name', fn) (modifiers that append ops pass { modifier: true }, they run last).
import { rand, seedOf, hashStr } from './prng.js';

export const MAX_GLYPHS = 280;
const effects = new Map();

/** Register an effect. fn(glyphs, t, ctx) returns the new op list (do not mutate input). */
export function define(name, fn, { modifier = false } = {}) {
  effects.set(name, { fn, modifier });
}

/** Names of every registered effect. */
export const names = () => [...effects.keys()];

/** Round to 3 decimals so op lists are byte-stable across engines; never -0. */
export const r3 = (v) => Math.round(v * 1000) / 1000 + 0;
export const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
export const ease = (p) => 1 - (1 - p) ** 3;

/** One op per code point: glyph i of the plain text, fully opaque, in place. */
export function plain(text) {
  return Array.from(String(text ?? '')).slice(0, MAX_GLYPHS)
    .map((ch, i) => ({ op: 'glyph', i, ch, dx: 0, dy: 0, a: 1, tone: 0 }));
}

/** Parse 'type+dust' into known effect entries, modifiers last, duplicates dropped. */
export function chain(effect) {
  const seen = new Set();
  const list = String(effect ?? '').split('+').map((s) => s.trim().toLowerCase())
    .filter((n) => effects.has(n) && !seen.has(n) && seen.add(n));
  return [...list.filter((n) => !effects.get(n).modifier), ...list.filter((n) => effects.get(n).modifier)];
}

function tidy(op) {
  const o = { ...op };
  for (const k of ['dx', 'dy', 'a', 'x', 'y', 'r']) if (k in o) o[k] = r3(o[k]);
  return o;
}

/** Draw ops for `text` under `effect` at time t (0..1) with `seed`. Never throws. */
export function frame(text, effect, t, seed = 0) {
  const base = plain(text);
  const tt = Number.isFinite(+t) ? clamp01(+t) : 1;
  if (tt >= 1) return base;
  const s = seedOf(seed);
  let ops = base;
  for (const name of chain(effect)) {
    const ctx = { n: base.length, seed: s ^ hashStr(name), rand };
    try {
      const out = effects.get(name).fn(ops, tt, ctx);
      if (Array.isArray(out)) ops = out;
    } catch {
      /* a broken effect leaves the previous ops in place */
    }
  }
  return ops.filter((o) => o.a > 0).map(tidy);
}
