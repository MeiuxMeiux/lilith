// Pin-a-spot island (feedback kit). The server emits [data-island=pin] only on answers to a
// curtain preview visitor or a staff session (those answers are private, no-store and vary
// by Cookie), so public pages never fetch this file. It installs the in-memory capture,
// adds one opener, and loads the sheet on first use. Spot math is shared with the staff view.
import { capture, install } from './report-capture.js';

/** A CSS path for `el`: its #id, else tag.class:nth-of-type steps up to one with an id. */
export function selectorOf(el, root = el?.ownerDocument?.body) {
  const ok = (s) => /^[A-Za-z][\w-]*$/.test(s);
  const steps = [];
  for (let e = el; e && e !== root && e.nodeType === 1 && steps.length < 6; e = e.parentElement) {
    if (e.id && ok(e.id)) { steps.unshift(`#${e.id}`); break; }
    let s = e.localName;
    const cls = [...e.classList].filter(ok).slice(0, 2);
    if (cls.length) s += `.${cls.join('.')}`;
    const sib = e.parentElement ? [...e.parentElement.children].filter((x) => x.localName === e.localName) : [];
    if (sib.length > 1) s += `:nth-of-type(${sib.indexOf(e) + 1})`;
    steps.unshift(s);
  }
  return steps.join(' > ').slice(0, 300);
}

const size = (d) => [Math.max(d.documentElement.scrollWidth, 1), Math.max(d.documentElement.scrollHeight, 1)];
const round = (v) => Math.round(Math.min(100, Math.max(0, v)) * 100) / 100;

/** The anchor for a click at page point (`pageX`, `pageY`) on `target`. */
export function anchorOf(target, pageX, pageY, w = window) {
  const d = w.document;
  const [W, H] = size(d);
  return {
    x_pct: round((pageX / W) * 100),
    y_pct: round((pageY / H) * 100),
    selector: selectorOf(target),
    viewport: `${w.innerWidth}x${w.innerHeight}`,
    skin: /^[a-z0-9-]{1,40}$/.test(d.documentElement.dataset.skin || '') ? d.documentElement.dataset.skin : '',
  };
}

/** Where a saved anchor sits now, in page px: by selector first, then by percent. */
export function spot(a, w = window) {
  const d = w.document;
  let el = null;
  try { el = a.selector ? d.querySelector(a.selector) : null; } catch { el = null; }
  if (el) {
    const r = el.getBoundingClientRect();
    return { x: r.left + w.scrollX + r.width / 2, y: r.top + w.scrollY + r.height / 2, by: 'selector' };
  }
  const [W, H] = size(d);
  return { x: (a.x_pct / 100) * W, y: (a.y_pct / 100) * H, by: 'percent' };
}

// The opener's own style (tokens only, a 44 px target kept clear of the page's corner).
const OPEN = `.li-pin-open{position:fixed;inset:auto auto 1rem 1rem;z-index:58;min-block-size:2.75rem;padding:.5rem 1rem;font:inherit;font-weight:600;cursor:pointer;appearance:none;border-radius:999px;color:var(--li-on-accent);background:var(--li-accent);border:1px solid var(--li-accent);box-shadow:0 .25rem 1rem color-mix(in srgb,var(--li-bg) 50%,transparent)}
body:has(.li-pin-open){padding-block-end:4.5rem}
.li-pin-open[aria-pressed=true]{opacity:.6}
.li-pin-open:focus-visible{outline:2px solid var(--li-accent-text);outline-offset:2px}`;

/** A role=button drop zone after `input`'s (now hidden) label, like the kit's li-file-drop:
 * click, Enter or Space browse; dropped or pasted files go to `input` as an `li-files` event. */
export function zone(input, text = 'Screenshots (up to 3): drop, paste or press Enter to browse') {
  const d = input.ownerDocument;
  const lab = input.closest('label') || input;
  const z = d.createElement('div');
  z.className = 'li-pin-drop';
  z.setAttribute('role', 'button');
  z.tabIndex = 0;
  z.textContent = text;
  lab.hidden = true;
  lab.after(z);
  const give = (fs) => fs?.length && input.dispatchEvent(new CustomEvent('li-files', { detail: [...fs] }));
  const over = (on) => (e) => { e.preventDefault(); z.classList.toggle('over', on); };
  z.addEventListener('click', () => input.click());
  z.addEventListener('keydown', (e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), input.click()));
  for (const t of ['dragenter', 'dragover']) z.addEventListener(t, over(true));
  z.addEventListener('dragleave', over(false));
  z.addEventListener('drop', (e) => { over(false)(e); give(e.dataTransfer?.files); });
  z.addEventListener('paste', (e) => give(e.clipboardData?.files) && e.preventDefault());
  return z;
}

export default function pin(el, load = () => import('./pin-sheet.js'), w = window) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  const d = w.document;
  if (d.adoptedStyleSheets && typeof CSSStyleSheet === 'function' && !d.liPinOpen) {
    d.liPinOpen = new CSSStyleSheet();
    d.liPinOpen.replaceSync(OPEN);
    d.adoptedStyleSheets = [...d.adoptedStyleSheets, d.liPinOpen];
  }
  const cap = capture();
  install(cap, w);
  const b = w.document.createElement('button');
  b.type = 'button';
  b.className = 'li-pin-open';
  b.textContent = 'Pin a comment';
  b.setAttribute('aria-pressed', 'false');
  el.append(b);
  let p;
  b.addEventListener('click', () => {
    p ??= load();
    p.then((m) => m.default(el, b, cap, w));
  });
  return b;
}
