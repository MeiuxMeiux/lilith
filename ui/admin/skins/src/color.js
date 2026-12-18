// Color math for the skin builder: #rrggbb <-> HSL, WCAG relative luminance and contrast.
// Same formula as ui/kit/tokens/contrast.sh (sRGB, 0.03928 knee), so warnings here match CI.

/** 3 or 6 hex digits, optional '#', any case -> lowercase '#rrggbb'; anything else -> ''. */
export function hex(s) {
  const m = String(s ?? '').trim().toLowerCase().match(/^#?([0-9a-f]{3}|[0-9a-f]{6})$/);
  if (!m) return '';
  return '#' + (m[1].length === 3 ? [...m[1]].map((c) => c + c).join('') : m[1]);
}

const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const byte = (v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, '0');

/** '#rrggbb' -> [h 0..360, s 0..1, l 0..1]. */
export function toHsl(h) {
  const [r, g, b] = rgb(hex(h) || '#000000').map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  const hue = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [(hue * 60 + 360) % 360, s, l];
}

/** HSL -> '#rrggbb' (s and l clamped to 0..1). */
export function fromHsl(h, s, l) {
  s = Math.min(1, Math.max(0, s));
  l = Math.min(1, Math.max(0, l));
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  const k = Math.floor((((h % 360) + 360) % 360) / 60);
  const [r, g, b] = [[c, x, 0], [x, c, 0], [0, c, x], [0, x, c], [x, 0, c], [c, 0, x]][k];
  return '#' + [r, g, b].map((v) => byte((v + m) * 255)).join('');
}

function chan(v) {
  v /= 255;
  return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}

export function luminance(h) {
  const [r, g, b] = rgb(hex(h) || '#000000').map(chan);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio of two '#rrggbb' colors (1..21). */
export function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/**
 * Walk `fg` lightness away from `bgs` until it reaches `min` against every one of them.
 * Keeps hue and saturation; tries the direction fg already leans first, then the other.
 */
export function ensure(fg, bgs, min) {
  const [h, s, l0] = toHsl(fg);
  const ok = (c) => bgs.every((b) => contrast(c, b) >= min);
  const first = luminance(fg) < luminance(bgs[0]) ? -1 : 1;
  for (const dir of [first, -first]) {
    for (let i = 0; i <= 100; i++) {
      const c = fromHsl(h, s, l0 + (dir * i) / 100);
      if (ok(c)) return c;
    }
  }
  const [w, k] = ['#ffffff', '#000000'];
  return Math.min(...bgs.map((b) => contrast(w, b))) >= Math.min(...bgs.map((b) => contrast(k, b))) ? w : k;
}

/** Two-digit alpha suffix for a 0..100 percentage. */
export const alpha = (pct) => byte((Math.min(100, Math.max(0, pct)) / 100) * 255);
