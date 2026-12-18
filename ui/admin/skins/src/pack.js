// Skin pack export/import. Export is a stored deterministic zip in the kernel pack layout:
// pack.toml (id, version, kind, name) + files/skin.toml + files/tokens.css (+ files/assets/
// background.<ext>), the payload exactly as lilith-skin loads it. Import takes that zip or
// an old .tar export and replays it through model.apply, so every value is validated the
// same way an edit is; export(import(export(s))) is byte-identical.
import { hex } from './color.js';
import { minFor } from './contrast.js';
import { ANIMATED, IMAGE_EXT, apply, initial } from './model.js';
import { ROLES, VARIANTS, generate } from './palette.js';
import { text, unpack } from './tar.js';
import { readTokens, writeTokens } from './tokens.js';
import { isZip, unzip, zip } from './zip.js';

const PAYLOAD = 'files/';
/** Pack version the builder stamps; the kernel keys installs by content digest. */
export const PACK_VERSION = '1.0.0';

function background(s) {
  const k = s.bg.kind;
  return k === 'animated' ? s.bg.preset : k === 'gradient' ? 'gradient' : k;
}

export function writeManifest(s) {
  const m = s.manifest;
  const q = (k, v) => `${k} = "${v}"`;
  return [
    '# Data-only skin manifest, made in the lilith skin builder. Fonts come from ui/kit/fonts/fonts.toml only.',
    q('name', m.name), q('id', m.id), q('default_variant', m.default_variant), q('motion', m.motion),
    q('background', background(s)), '', '[fonts]',
    q('display', s.fonts.display), q('body', s.fonts.body), q('mono', s.fonts.mono),
  ].join('\n') + '\n';
}

/** Flat `key = "value"` TOML (with one [fonts] table), as skin packs use it. */
export function readManifest(src) {
  const out = { fonts: {} };
  let table = out;
  for (const line of String(src).split('\n')) {
    if (/^\s*\[fonts\]\s*$/.test(line)) table = out.fonts;
    const m = line.match(/^\s*([a-z_]+)\s*=\s*"((?:[^"\\]|\\.)*)"\s*$/);
    if (m) table[m[1]] = m[2].replace(/\\(.)/g, '$1');
  }
  return out;
}

/** State -> {path: string | Uint8Array}. */
export function exportFiles(s) {
  const files = { 'skin.toml': writeManifest(s), 'tokens.css': writeTokens(s) };
  if (s.asset) files[`assets/background.${s.asset.ext}`] = s.asset.bytes;
  return files;
}

const tq = (v) => `"${String(v).replace(/[\\"]/g, '\\$&')}"`;

/** pack.toml: exactly the four keys the kernel Manifest allows (deny_unknown_fields). */
export const writePackToml = (s) =>
  `id = ${tq(s.manifest.id)}\nversion = ${tq(PACK_VERSION)}\nkind = "skin"\nname = ${tq(s.manifest.name)}\n`;

/** State -> stored zip bytes the kernel packs::Installer accepts. */
export function exportPack(s) {
  const files = { 'pack.toml': writePackToml(s) };
  for (const [k, v] of Object.entries(exportFiles(s))) files[PAYLOAD + k] = v;
  return zip(files);
}

/** {path: string | Uint8Array} -> state. Needs skin.toml and tokens.css. */
export function importFiles(files) {
  if (!files['skin.toml'] || !files['tokens.css']) throw new Error('a skin pack needs skin.toml and tokens.css');
  const m = readManifest(text(files['skin.toml']));
  const t = readTokens(text(files['tokens.css']));
  const ev = [
    { op: 'name', value: m.name }, { op: 'id', value: m.id }, { op: 'variant', value: m.default_variant },
    { op: 'motion', value: m.motion }, ...['display', 'body', 'mono'].map((slot) => ({ op: 'font', slot, value: m.fonts[slot] })),
  ];
  let s = ev.reduce(apply, initial());
  s = apply(s, { op: 'seed', value: t.seed || t[m.default_variant === 'light' ? 'light' : 'dark'].accent });
  const gen = generate(s.seed, minFor(s.manifest.id));
  for (const variant of VARIANTS)
    for (const role of ROLES) {
      const v = hex(t[variant][role]);
      if (v && v !== gen[variant][role]) s = apply(s, { op: 'role', variant, role, value: v });
    }
  const md = String(t.dark['radius-md'] ?? '').match(/^([\d.]+)rem$/);
  if (md) s = apply(s, { op: 'radius', value: parseFloat(md[1]) });
  const glow = String(t.dark.glow ?? '').match(/^0 0 (\d+)px #[0-9a-f]{6}([0-9a-f]{2})$/);
  if (glow) s = apply(s, { op: 'glow', size: +glow[1], strength: (parseInt(glow[2], 16) / 255) * 100 });
  const asset = Object.keys(files).find((k) => /^assets\/background\.[a-z]+$/.test(k));
  const ext = asset?.split('.').pop();
  if (asset && IMAGE_EXT.includes(ext)) s = apply(s, { op: 'asset', value: { ext, bytes: files[asset] } });
  const tex = String(t.dark.texture ?? '');
  const lin = tex.match(/^linear-gradient\((\d+)deg, #[0-9a-f]{6}([0-9a-f]{2})/);
  const rad = tex.match(/^radial-gradient\([^,]*, #[0-9a-f]{6}([0-9a-f]{2})/);
  const a = lin?.[2] ?? rad?.[1];
  const b = m.background;
  const kind = b === 'flat' || (b === 'image' && s.asset) ? b : ANIMATED.includes(b) ? 'animated' : 'gradient';
  return apply(s, {
    op: 'bg', kind, preset: ANIMATED.includes(b) ? b : undefined, shape: lin ? 'linear' : 'radial',
    angle: lin ? +lin[1] : undefined, strength: a ? (parseInt(a, 16) / 255) * 100 : undefined,
  });
}

/** Zip pack -> payload files; a pack.toml that is not kind = "skin" is refused. */
function payload(entries) {
  const man = entries['pack.toml'];
  if (!man) throw new Error('a pack needs pack.toml');
  if (readManifest(text(man)).kind !== 'skin') throw new Error('not a skin pack (kind must be "skin")');
  const out = {};
  for (const [k, v] of Object.entries(entries)) if (k.startsWith(PAYLOAD)) out[k.slice(PAYLOAD.length)] = v;
  return out;
}

/** Zip bytes (or an old ustar export) -> state. */
export const importPack = (buf) => importFiles(isZip(buf) ? payload(unzip(buf)) : unpack(buf));
