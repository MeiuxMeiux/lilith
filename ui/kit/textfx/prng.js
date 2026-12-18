// Stateless seeded randomness for li-textfx. No Math.random, no clock: every value is a
// pure function of its integer inputs, so a frame depends only on (text, effect, seed, t).

/** 32-bit finalizer (avalanche mix) of an unsigned integer. */
function mix(h) {
  h ^= h >>> 16;
  h = Math.imul(h, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  h ^= h >>> 16;
  return h >>> 0;
}

/** Hash a string to an unsigned 32-bit integer (FNV-1a over UTF-16 units). */
export function hashStr(s) {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193);
  return h >>> 0;
}

/** Uniform float in [0, 1) keyed on a seed and any number of integers. */
export function rand(seed, ...keys) {
  let h = mix((seed >>> 0) ^ 0x9e3779b9);
  for (const k of keys) h = mix(h ^ Math.imul((k | 0) + 0x632be5ab, 0x27d4eb2d));
  return h / 4294967296;
}

/** Normalize any seed attribute (number or string) to an unsigned 32-bit integer. */
export function seedOf(v) {
  const n = Number(v);
  if (Number.isFinite(n)) return Math.trunc(n) >>> 0;
  return hashStr(String(v ?? ''));
}
