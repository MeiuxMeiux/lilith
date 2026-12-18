// Preview swatches: token classes (.sw.t-accent ...) read --pv-<token>, set per season and
// variant in one constructable sheet adopted by the panel's shadow root (never style=).
// Only slug ids and #rrggbb values reach the sheet; anything else is left out.
import { TOKENS } from './api.js';

const ID = /^[a-z0-9-]{1,32}$/;
const HEX = /^#[0-9a-f]{6}$/i;

/** One rule per season and variant: [data-preview="id"][data-variant="dark"] { --pv-accent: ... } */
export function rules(seasons) {
  const out = [];
  for (const s of seasons) {
    if (!ID.test(s?.id ?? '')) continue;
    for (const v of ['dark', 'light']) {
      const body = TOKENS.filter((t) => HEX.test(s[v]?.[t] ?? '')).map((t) => `--pv-${t}: ${s[v][t]};`).join(' ');
      if (body) out.push(`[data-preview="${s.id}"][data-variant="${v}"] { ${body} }`);
    }
  }
  return out.join('\n');
}

/** A sheet appended once to `root.adoptedStyleSheets`; returns an update(seasons) function. */
export function sheet(root) {
  let own = null;
  try {
    own = new CSSStyleSheet();
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
  } catch {
    own = null;
  }
  return (seasons) => own?.replaceSync(rules(seasons));
}
