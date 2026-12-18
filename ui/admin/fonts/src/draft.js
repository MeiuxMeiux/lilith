// Font roles on a skin draft. A pick rewrites one `--li-font-<role>` token line in the
// draft's tokens.css (plus the matching [fonts] key in skin.toml, so the pack stays
// self-consistent); every other byte of the pack is left as it was. Drafts move only
// through the SkinStore seam (ui/admin/skins/src/store.js): load latest, saveDraft new rev.
// Drafts are the builder's stored zip (payload under files/); an old ustar draft still
// opens and is saved back as ustar, so a pick never changes a draft's format.
import { families, stack } from '../../skins/src/fonts.js';
import { readManifest } from '../../skins/src/pack.js';
import { pack, text, unpack } from '../../skins/src/tar.js';
import { isZip, unzip, zip } from '../../skins/src/zip.js';

const PAYLOAD = 'files/';

/** Pack bytes -> {files: payload by path, close(files) -> pack bytes in the same format}. */
export function openDraft(bytes) {
  if (!isZip(bytes)) return { files: unpack(bytes), close: pack };
  const all = unzip(bytes);
  const files = {};
  for (const [k, v] of Object.entries(all)) if (k.startsWith(PAYLOAD)) files[k.slice(PAYLOAD.length)] = v;
  const close = (next) => {
    const out = Object.fromEntries(Object.entries(all).filter(([k]) => !k.startsWith(PAYLOAD)));
    for (const [k, v] of Object.entries(next)) out[PAYLOAD + k] = v;
    return zip(out);
  };
  return { files, close };
}

export const ROLES = ['display', 'body', 'mono'];
export { families, stack };

const check = (role, family) => {
  if (!ROLES.includes(role)) throw new Error(`Unknown font role "${role}".`);
  if (!families('any').includes(family)) throw new Error(`"${family}" is not one of the self-hosted faces.`);
};

/** Pack bytes -> {display, body, mono} from its skin.toml. */
export const fontsOf = (bytes) => readManifest(text(openDraft(bytes).files['skin.toml'] ?? '')).fonts;

/** Pack bytes -> new pack bytes with only the role's font token (and manifest key) changed. */
export function setFont(bytes, role, family) {
  check(role, family);
  const { files, close } = openDraft(bytes);
  if (!files['tokens.css'] || !files['skin.toml']) throw new Error('The draft is not a skin pack.');
  const css = text(files['tokens.css']);
  const tok = new RegExp(`^(\\s*--li-font-${role}:\\s*)[^;\\n]*;`, 'm');
  if (!tok.test(css)) throw new Error(`The draft has no --li-font-${role} token.`);
  files['tokens.css'] = css.replace(tok, (_, head) => `${head}${stack(family)};`);
  const toml = text(files['skin.toml']);
  const at = toml.search(/^\[fonts\]\s*$/m);
  if (at >= 0) {
    const key = new RegExp(`^${role} = "[^"\\n]*"$`, 'm');
    files['skin.toml'] = toml.slice(0, at) + toml.slice(at).replace(key, () => `${role} = "${family}"`);
  }
  return close(files);
}

/** Load the latest draft, set one role, save a NEW revision. Returns {id, rev}. */
export async function pickFont(store, id, role, family) {
  check(role, family);
  const cur = await store.load(id);
  if (!cur) throw new Error(`Skin "${id}" has no draft yet. Save one from the skin builder first.`);
  return store.saveDraft(id, setFont(cur, role, family));
}

const LOCAL = /^\/(?!\/)[A-Za-z0-9._/-]+\.woff2$/;

/** One @font-face for a self-hosted woff2 (same-origin absolute path only), swap display. */
export function fontFace({ family, file, weight = '400', style = 'normal' }) {
  if (!families('any').includes(family) && !/^[A-Za-z0-9 -]{1,64}$/.test(family)) throw new Error('Bad family name.');
  if (!LOCAL.test(file) || file.includes('..')) throw new Error('Font files must be same-origin paths ending in .woff2.');
  if (!/^\d{3}( \d{3})?$/.test(weight) || !/^(normal|italic)$/.test(style)) throw new Error('Bad weight or style.');
  return `@font-face{font-family:"${family}";src:url("${file}") format("woff2");font-weight:${weight};font-style:${style};font-display:swap}`;
}
