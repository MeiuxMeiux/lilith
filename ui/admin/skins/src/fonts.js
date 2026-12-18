// Type pairing comes from ui/kit/fonts/fonts.toml only (vendored, self-hosted files); the
// catalog is read from that file at build time, never from a font CDN.
import toml from '../../../kit/fonts/fonts.toml?raw';

/** [{family, role}] in file order, one entry per family (italic files collapse). */
export function catalog(text = toml) {
  const out = [];
  let fam = '';
  for (const line of text.split('\n')) {
    const m = line.match(/^(family|role) = "([^"]+)"$/);
    if (!m) continue;
    if (m[1] === 'family') fam = m[2];
    else if (fam && !out.some((f) => f.family === fam)) out.push({ family: fam, role: m[2] });
  }
  return out;
}

export const FONTS = catalog();
export const families = (role) => FONTS.filter((f) => f.role === role || role === 'any').map((f) => f.family);

// Generic fallbacks per family class; serif families of the catalog are listed here.
const SERIF = new Set(['Playfair Display', 'Lora']);
const STACK = {
  sans: 'ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif',
  serif: 'ui-serif, Georgia, serif',
  mono: 'ui-monospace, "SF Mono", Menlo, Consolas, monospace',
};

/** CSS font-family value for a catalog family: the family, then a safe fallback stack. */
export function stack(family) {
  const role = FONTS.find((f) => f.family === family)?.role;
  const cls = role === 'mono' ? 'mono' : SERIF.has(family) ? 'serif' : 'sans';
  return `"${family}", ${STACK[cls]}`;
}
