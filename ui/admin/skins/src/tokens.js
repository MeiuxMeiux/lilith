// tokens.css in the exact layout lilith-skin (U3-06) and skins/check.sh read: the dark
// variant in `:root, [data-theme="dark"]` (the loader's default block), the light one in
// `[data-theme="light"]`, one `--li-*: value;` per line, colors #rrggbb, CSS gradients only
// (no url()), and a reduced-motion block zeroing every motion token the skin sets.
import { alpha } from './color.js';
import { stack } from './fonts.js';
import { colors } from './model.js';
import { ROLES } from './palette.js';

const MOTION_MS = { none: [0, 0, 0], lively: [160, 300, 600] }; // subtle inherits the kit's
const SPEEDS = ['fast', 'base', 'slow'];
const rem = (n) => `${+n.toFixed(3)}rem`;

function texture(s, accent) {
  const { kind, shape, angle, strength } = s.bg;
  if (kind === 'flat' || kind === 'image') return 'none';
  const tint = accent + alpha(strength);
  return shape === 'linear'
    ? `linear-gradient(${angle}deg, ${tint}, transparent 60%)`
    : `radial-gradient(ellipse at 20% 0%, ${tint}, transparent 60%)`;
}

/** Per-variant token maps (key without `--li-`), in output order. */
export function tokenMaps(s) {
  const c = colors(s);
  const ms = MOTION_MS[s.manifest.motion];
  const head = {
    'font-display': stack(s.fonts.display),
    'font-body': stack(s.fonts.body),
    'font-mono': stack(s.fonts.mono),
    ...(ms ? Object.fromEntries(SPEEDS.map((k, i) => [`motion-${k}`, `${ms[i]}ms`])) : {}),
    'radius-sm': rem(s.radius / 2),
    'radius-md': rem(s.radius),
    'radius-lg': rem((s.radius * 5) / 3),
  };
  const block = (v) => ({
    ...Object.fromEntries(ROLES.map((r) => [r, c[v][r]])),
    'shadow-sm': v === 'dark' ? '0 1px 2px #00000066' : `0 1px 2px ${c[v].text}1f`,
    'shadow-md': v === 'dark' ? '0 6px 20px #00000088' : `0 6px 20px ${c[v].text}29`,
    glow: `0 0 ${s.glow.size}px ${c[v].accent}${alpha(s.glow.strength)}`,
    texture: texture(s, c[v].accent),
  });
  return { dark: { ...head, ...block('dark') }, light: block('light'), motion: !!ms };
}

const decl = (m, pad = '  ') => Object.entries(m).map(([k, v]) => `${pad}--li-${k}: ${v};`);

export function writeTokens(s) {
  const t = tokenMaps(s);
  const out = [
    `/* Skin "${s.manifest.id}": made in the lilith skin builder from seed ${s.seed}. Data only; colors are #rrggbb. */`,
    ':root, [data-theme="dark"] {', ...decl(t.dark), '}',
    '[data-theme="light"] {', ...decl(t.light), '}',
  ];
  if (t.motion) {
    const zero = Object.fromEntries(SPEEDS.map((k) => [`motion-${k}`, '0ms']));
    out.push('@media (prefers-reduced-motion: reduce) {', '  :root, [data-theme="dark"], [data-theme="light"] {', ...decl(zero, '    '), '  }', '}');
  }
  return out.join('\n') + '\n';
}

/** Parse any skin tokens.css: {dark: {k: v}, light: {k: v}, seed}. @media blocks are skipped. */
export function readTokens(css) {
  const out = { dark: {}, light: {}, seed: '' };
  let v = null;
  let media = false;
  for (const raw of String(css).split('\n')) {
    const line = raw.trim();
    const seed = line.match(/from seed (#[0-9a-f]{6})\b/);
    if (seed && !out.seed) out.seed = seed[1];
    if (line.startsWith('@media')) media = true;
    else if (media && raw.startsWith('}')) media = false;
    else if (!media && line.endsWith('{')) v = line.includes('[data-theme="light"]') ? 'light' : 'dark';
    else if (!media && v) {
      const d = line.match(/^--li-([a-z0-9-]+):\s*(.+?);$/);
      if (d && !(d[1] in out[v])) out[v][d[1]] = d[2];
    }
  }
  return out;
}
