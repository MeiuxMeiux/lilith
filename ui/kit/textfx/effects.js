// The built-in li-textfx effects. Each is pure: glyph ops in, glyph ops out, randomness
// only through ctx.rand(ctx.seed, ...ints). Glyph op: { op:'glyph', i, ch, dx, dy, a, tone }
// with dx in glyph widths, dy in em, a alpha 0..1, tone 0 = text colour, 1 = accent.
// Dot op (modifiers): { op:'dot', x, y, r, a } with x in glyph widths, y and r in em.
import { define, clamp01, ease } from './registry.js';

const NOISE = 'ABCDEFGHJKLMNPQRSTUVWXYZ0123456789#%&*+=?<>/';
const blank = (ch) => /\s/.test(ch);
const pick = (ctx, ...k) => NOISE[Math.floor(ctx.rand(ctx.seed, ...k) * NOISE.length)];

// type: glyphs appear left to right; the leading glyph fades in, accent-toned.
define('type', (gs, t, { n }) => gs.map((g) => {
  const a = clamp01(t * (n + 1) - g.i);
  return { ...g, a: Math.min(g.a, a), tone: a > 0 && a < 1 ? 1 : g.tone };
}));

// scramble: each glyph shows noise until its seeded resolve time, then the real glyph.
define('scramble', (gs, t, ctx) => {
  const step = Math.floor(t * 30);
  return gs.map((g) => {
    if (blank(g.ch) || t >= 0.15 + ctx.rand(ctx.seed, g.i) * 0.75) return g;
    return { ...g, ch: pick(ctx, g.i, step), tone: 1 };
  });
});

// cascade: glyphs drop in from above in a staggered wave.
define('cascade', (gs, t, { n }) => gs.map((g) => {
  const p = clamp01((t - (g.i / Math.max(1, n)) * 0.6) / 0.4);
  return { ...g, dy: g.dy - (1 - ease(p)) * 1.2, a: g.a * p };
}));

// wipe: a soft edge sweeps left to right; glyphs inside the edge are accent-toned.
define('wipe', (gs, t, { n }) => gs.map((g) => {
  const a = clamp01((t * (n + 3) - 1.5 - g.i) / 1.5);
  return { ...g, a: g.a * a, tone: a > 0 && a < 1 ? 1 : g.tone };
}));

// dissolve: each glyph fades in at its own seeded moment with a small settling drift.
define('dissolve', (gs, t, ctx) => gs.map((g) => {
  const p = clamp01((t - ctx.rand(ctx.seed, g.i) * 0.7) / 0.3);
  return { ...g, a: g.a * p, dy: g.dy + (1 - p) * (ctx.rand(ctx.seed, g.i, 1) - 0.5) * 0.4 };
}));

// glitch: seeded jolts that shrink to nothing; jolted glyphs shift, swap and turn accent.
define('glitch', (gs, t, ctx) => {
  const step = Math.floor(t * 24);
  const amp = 1 - t;
  return gs.map((g) => {
    if (ctx.rand(ctx.seed, g.i, step) >= 0.35 * amp) return g;
    const swap = !blank(g.ch) && ctx.rand(ctx.seed, g.i, step, 1) < 0.4;
    return {
      ...g,
      ch: swap ? pick(ctx, g.i, step, 2) : g.ch,
      dx: g.dx + (ctx.rand(ctx.seed, g.i, step, 3) - 0.5) * 1.6 * amp,
      dy: g.dy + (ctx.rand(ctx.seed, g.i, step, 4) - 0.5) * 0.3 * amp,
      tone: 1,
    };
  });
});

// dust (modifier): motes rise off the text and fade out as t reaches 1.
define('dust', (gs, t, ctx) => {
  const n = Math.max(1, ctx.n);
  const count = Math.min(64, n * 2);
  const dots = [];
  for (let j = 0; j < count; j++) {
    const r = (k) => ctx.rand(ctx.seed, j, k);
    const life = clamp01(t * 1.4 - r(0) * 0.4);
    const a = Math.sin(Math.PI * life) * (1 - t) * (0.4 + r(1) * 0.6);
    if (a <= 0) continue;
    dots.push({ op: 'dot', x: r(2) * n + (r(3) - 0.5) * life, y: 0.5 - r(4) * 0.5 - life * (0.6 + r(5)), r: 0.03 + r(6) * 0.05, a });
  }
  return [...gs, ...dots];
}, { modifier: true });
