// li-player queue: pure state, no DOM. A queue is { tracks, order, at, shuffle, repeat, t }.
// `order` is the play order (identity, or a seeded shuffle that keeps the current track
// first); `at` indexes `order`. Every op returns a new queue, so the element and tests share
// one model. save/restore round-trip through sessionStorage, so the queue and position
// survive a full page navigation; inside a persistent shell region the element never unmounts.

export const REPEATS = ['all', 'one', 'off'];
const KEY = 'li-player';

const clean = (t) =>
  t && typeof t.src === 'string' && t.src
    ? { src: t.src, title: String(t.title ?? ''), artist: String(t.artist ?? ''), album: String(t.album ?? ''), art: String(t.art ?? '') }
    : null;

// Small seeded PRNG (mulberry32): the shuffle order is reproducible in tests.
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const ident = (n) => Array.from({ length: n }, (_, i) => i);

export function shuffled(n, first, seed) {
  const rest = ident(n).filter((i) => i !== first);
  const r = rng(seed);
  for (let i = rest.length - 1; i > 0; i--) {
    const j = Math.floor(r() * (i + 1));
    [rest[i], rest[j]] = [rest[j], rest[i]];
  }
  return first >= 0 && first < n ? [first, ...rest] : rest;
}

export function create(tracks = [], { index = 0, shuffle = false, repeat = 'all', seed = 1 } = {}) {
  const list = (Array.isArray(tracks) ? tracks : []).map(clean).filter(Boolean);
  const i = Math.min(Math.max(0, index | 0), Math.max(0, list.length - 1));
  const q = { tracks: list, order: ident(list.length), at: i, shuffle: false, repeat: REPEATS.includes(repeat) ? repeat : 'all', t: 0, seed };
  return shuffle ? toggleShuffle(q) : q;
}

/** Index into `tracks` of the current track (-1 when empty). */
export const index = (q) => (q.tracks.length ? q.order[q.at] : -1);
export const current = (q) => q.tracks[index(q)] ?? null;

/** Position in `order` that `step` (+1/-1) leads to, or -1 at the end with repeat off. */
function step(q, dir) {
  const n = q.order.length;
  if (!n) return -1;
  const to = q.at + dir;
  if (to >= 0 && to < n) return to;
  return q.repeat === 'off' ? -1 : (to + n) % n;
}

/** The track a `next` would play (for preloading), or null. */
export const upNext = (q) => {
  const to = step(q, 1);
  return to < 0 ? null : q.tracks[q.order[to]];
};

export function next(q) {
  const to = step(q, 1);
  return to < 0 ? q : { ...q, at: to, t: 0 };
}

/** Previous track; after 3 s into a track, back to its start instead (player convention). */
export function prev(q, t = 0) {
  if (t > 3) return { ...q, t: 0 };
  const to = step(q, -1);
  return to < 0 ? { ...q, t: 0 } : { ...q, at: to, t: 0 };
}

/** What happens when a track ends: repeat one replays, repeat off stops at the end. */
export function ended(q) {
  if (q.repeat === 'one') return { q: { ...q, t: 0 }, play: true };
  const to = step(q, 1);
  return to < 0 ? { q: { ...q, t: 0 }, play: false } : { q: { ...q, at: to, t: 0 }, play: true };
}

export function jump(q, trackIndex) {
  const at = q.order.indexOf(trackIndex);
  return at < 0 ? q : { ...q, at, t: 0 };
}

export function toggleShuffle(q) {
  const cur = index(q);
  const seed = (q.seed ?? 1) + 1;
  if (q.shuffle) return { ...q, shuffle: false, order: ident(q.tracks.length), at: Math.max(0, cur), seed };
  return { ...q, shuffle: true, order: shuffled(q.tracks.length, cur, seed), at: 0, seed };
}

export const cycleRepeat = (q) => ({ ...q, repeat: REPEATS[(REPEATS.indexOf(q.repeat) + 1) % REPEATS.length] });

export function save(q, store, key = KEY) {
  try {
    store?.setItem(key, JSON.stringify(q));
  } catch {
    /* storage full, blocked or private mode: the queue still plays, it just won't survive a reload */
  }
}

/** Restore a saved queue; anything malformed comes back as null (caller starts fresh). */
export function restore(store, key = KEY) {
  let raw;
  try {
    raw = JSON.parse(store?.getItem(key) ?? 'null');
  } catch {
    return null;
  }
  if (!raw || !Array.isArray(raw.tracks) || !Array.isArray(raw.order)) return null;
  const tracks = raw.tracks.map(clean);
  const n = tracks.length;
  const okOrder = raw.order.length === n && new Set(raw.order).size === n && raw.order.every((i) => Number.isInteger(i) && i >= 0 && i < n);
  if (!n || tracks.includes(null) || !okOrder || !Number.isInteger(raw.at) || raw.at < 0 || raw.at >= n) return null;
  const t = Number.isFinite(raw.t) && raw.t > 0 ? raw.t : 0;
  return { tracks, order: raw.order, at: raw.at, shuffle: !!raw.shuffle, repeat: REPEATS.includes(raw.repeat) ? raw.repeat : 'all', t, seed: Number(raw.seed) || 1 };
}

export function fmt(s) {
  const v = Number.isFinite(s) && s > 0 ? Math.floor(s) : 0;
  return `${Math.floor(v / 60)}:${String(v % 60).padStart(2, '0')}`;
}
