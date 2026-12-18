// Builder state and the pure edits on it. State is immutable: every edit returns a new
// object, so undo/redo (history.js) is a stack of references. Colors are derived:
// resolve(seed, locked) with the contrast floor of the skin id, never stored twice.
import { hex } from './color.js';
import { minFor } from './contrast.js';
import { families } from './fonts.js';
import { ROLES, VARIANTS, resolve } from './palette.js';

export const MOTION = ['none', 'subtle', 'lively'];
export const BG_KINDS = ['flat', 'gradient', 'animated', 'image'];
export const ANIMATED = ['gradient-drift', 'shimmer', 'particle-field'];
export const IMAGE_EXT = ['webp', 'png', 'jpg'];
export const IMAGE_MAX = 256 * 1024; // lilith-skin refuses larger pack files

export function initial() {
  return {
    manifest: { name: 'Nocturne Draft', id: 'nocturne-draft', default_variant: 'dark', motion: 'subtle' },
    fonts: { display: families('display')[0], body: families('body')[0], mono: families('mono')[0] },
    seed: '#ff7a3d', // data, not styling: the starting seed of the palette
    locked: { dark: {}, light: {} },
    radius: 0.75,
    glow: { size: 24, strength: 33 },
    bg: { kind: 'gradient', shape: 'radial', angle: 180, strength: 33, preset: ANIMATED[0] },
    asset: null,
  };
}

export const colors = (s) => resolve(s.seed, s.locked, minFor(s.manifest.id));

const clamp = (n, lo, hi, d) => (Number.isFinite(+n) ? Math.min(hi, Math.max(lo, +n)) : d);
const pick = (v, list, d) => (list.includes(v) ? v : d);
const text = (v, max) => String(v ?? '').replace(/[\u0000-\u001f\u007f"\\]/g, '').slice(0, max);
const slug = (v) => String(v ?? '').toLowerCase().replace(/[^a-z0-9-]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 48);

/** Apply one edit `{op, ...}`; unknown ops and invalid values leave the state unchanged. */
export function apply(s, e) {
  switch (e.op) {
    case 'seed':
      return hex(e.value) ? { ...s, seed: hex(e.value) } : s;
    case 'role': {
      const v = hex(e.value);
      if (!v || !VARIANTS.includes(e.variant) || !ROLES.includes(e.role)) return s;
      return { ...s, locked: { ...s.locked, [e.variant]: { ...s.locked[e.variant], [e.role]: v } } };
    }
    case 'unlock': {
      if (!VARIANTS.includes(e.variant)) return s;
      const { [e.role]: _, ...rest } = s.locked[e.variant];
      return { ...s, locked: { ...s.locked, [e.variant]: rest } };
    }
    case 'name':
      return text(e.value, 60).trim() ? { ...s, manifest: { ...s.manifest, name: text(e.value, 60) } } : s;
    case 'id':
      return slug(e.value) ? { ...s, manifest: { ...s.manifest, id: slug(e.value) } } : s;
    case 'variant':
      return { ...s, manifest: { ...s.manifest, default_variant: pick(e.value, VARIANTS, s.manifest.default_variant) } };
    case 'motion':
      return { ...s, manifest: { ...s.manifest, motion: pick(e.value, MOTION, s.manifest.motion) } };
    case 'font': {
      const ok = ['display', 'body', 'mono'].includes(e.slot) && families('any').includes(e.value);
      return ok ? { ...s, fonts: { ...s.fonts, [e.slot]: e.value } } : s;
    }
    case 'radius':
      return { ...s, radius: +clamp(e.value, 0, 2, s.radius).toFixed(3) };
    case 'glow':
      return { ...s, glow: { size: Math.round(clamp(e.size ?? s.glow.size, 0, 64, 24)), strength: Math.round(clamp(e.strength ?? s.glow.strength, 0, 100, 33)) } };
    case 'bg':
      if ((e.kind ?? s.bg.kind) === 'image' && !s.asset) return s; // image needs an asset first
      return {
        ...s,
        bg: {
          kind: pick(e.kind ?? s.bg.kind, BG_KINDS, s.bg.kind),
          shape: pick(e.shape ?? s.bg.shape, ['radial', 'linear'], s.bg.shape),
          angle: Math.round(clamp(e.angle ?? s.bg.angle, 0, 360, 180)),
          strength: Math.round(clamp(e.strength ?? s.bg.strength, 0, 100, 33)),
          preset: pick(e.preset ?? s.bg.preset, ANIMATED, s.bg.preset),
        },
      };
    case 'asset': {
      const a = e.value;
      if (a === null) return { ...s, asset: null, bg: s.bg.kind === 'image' ? { ...s.bg, kind: 'gradient' } : s.bg };
      const ok = a && IMAGE_EXT.includes(a.ext) && a.bytes instanceof Uint8Array && a.bytes.length <= IMAGE_MAX;
      return ok ? { ...s, asset: { ext: a.ext, bytes: a.bytes }, bg: { ...s.bg, kind: 'image' } } : s;
    }
    case 'load':
      return e.value?.manifest ? e.value : s;
    default:
      return s;
  }
}
