// Pin sheet (lazy, feedback kit): pick a spot, mark it, then the report form with the spot
// as hidden fields and the captured lines listed for review. Only what is left in the list
// when Send is pressed is added to the description, scrubbed (report-capture.payload).
import { review } from './report-capture.js';
import { anchorOf, spot, zone } from './pin.js';

const BODY_MAX = 8000; // plugins/tickets check::BODY_MAX
const FIELDS = ['x_pct', 'y_pct', 'selector', 'viewport', 'skin'];

function h(d, tag, cls, text) {
  const e = d.createElement(tag);
  if (cls) e.className = cls;
  if (text) e.textContent = text;
  return e;
}

// Own styles, adopted once (CSSOM, CSP-clean); skin tokens only, thin themed scrollbars.
const CSS = `.li-pin-layer{position:fixed;inset:0;z-index:60;cursor:crosshair;background:color-mix(in srgb,var(--li-bg) 25%,transparent)}
.li-pin-hint{position:fixed;inset:auto 1rem 1rem;margin:0;padding:.75rem 1rem;border-radius:.5rem;background:var(--li-surface);color:var(--li-on-surface);border:1px solid var(--li-border)}
.li-pin-mark{position:absolute;left:var(--li-pin-x);top:var(--li-pin-y);z-index:59;width:1.25rem;height:1.25rem;margin:-.625rem 0 0 -.625rem;border-radius:50%;background:var(--li-accent);box-shadow:0 0 0 .25rem color-mix(in srgb,var(--li-accent) 35%,transparent);pointer-events:none}
.li-pin-sheet{position:fixed;inset:auto 0 0;z-index:61;max-height:70dvh;overflow:auto;overscroll-behavior:contain;padding:1rem;background:var(--li-surface);color:var(--li-on-surface);border-top:1px solid var(--li-border);scrollbar-width:thin;scrollbar-color:var(--li-scrollbar-thumb) var(--li-scrollbar-track)}
.li-pin-review{display:grid;gap:.25rem;margin:0;padding:0;list-style:none;max-height:10rem;overflow:auto;scrollbar-width:thin}
.li-pin-review li{display:flex;gap:.5rem;align-items:start;justify-content:space-between;min-width:0}
.li-pin-review code{font-family:var(--li-font-mono);overflow-wrap:anywhere;min-width:0;color:var(--li-muted)}
.li-pin-sheet form{display:grid;gap:1rem;min-width:0}
.li-pin-sheet label{display:grid;gap:.25rem;min-width:0}
.li-pin-sheet input,.li-pin-sheet textarea{font:inherit;min-block-size:2.75rem;max-width:100%;color:var(--li-text);background:var(--li-surface);border:1px solid var(--li-border);border-radius:.5rem;padding:.5rem .75rem;resize:vertical;scrollbar-width:thin;scrollbar-color:var(--li-scrollbar-thumb) var(--li-scrollbar-track)}
.li-pin-sheet [role=radiogroup]{display:flex;flex-wrap:wrap;gap:.5rem}
.li-pin-sheet button{min-block-size:2.75rem;padding:.5rem 1rem;font:inherit;font-weight:600;cursor:pointer;border-radius:.5rem;appearance:none;color:var(--li-on-surface);background:var(--li-surface);border:1px solid var(--li-border)}
.li-pin-sheet [aria-checked=true],.li-pin-sheet button[type=submit]{color:var(--li-on-accent);background:var(--li-accent);border-color:var(--li-accent)}
.li-pin-sheet button[type=submit]{justify-self:start}
.li-pin-sheet button:disabled{opacity:.5;cursor:wait}
.li-pin-close{display:block;margin:0 0 .5rem auto}
.li-pin-drop{display:grid;place-items:center;min-block-size:2.75rem;padding:1rem;border:2px dashed var(--li-border);border-radius:.5rem;color:var(--li-muted);text-align:center;cursor:pointer}
.li-pin-drop.over{border-color:var(--li-accent);color:var(--li-text)}
.li-pin-sheet ul:not(.li-pin-review){display:flex;flex-wrap:wrap;gap:.5rem;margin:0;padding:0;list-style:none}
.li-pin-sheet li img{display:block;max-width:6rem;height:auto;border-radius:.25rem;border:1px solid var(--li-border)}
.li-pin-sheet [role=status]:empty,.li-pin-sheet [hidden]{display:none}
.li-pin-sheet :focus-visible{outline:2px solid var(--li-accent-text);outline-offset:2px}
@media (min-width:48rem){.li-pin-sheet{inset:auto 1rem 1rem auto;width:28rem;border:1px solid var(--li-border);border-radius:.75rem}}
@media (prefers-reduced-motion:no-preference){.li-pin-mark{transition:transform .2s}}`;
function adopt(d) {
  if (!d.adoptedStyleSheets || typeof CSSStyleSheet !== 'function' || d.liPinCss) return;
  const s = new CSSStyleSheet();
  s.replaceSync(CSS);
  d.adoptedStyleSheets = [...d.adoptedStyleSheets, s];
  d.liPinCss = s;
}

/** Overlay until one click (resolves the anchor) or Escape (resolves null). */
export function pick(w = window) {
  const d = w.document;
  const layer = h(d, 'div', 'li-pin-layer');
  layer.setAttribute('role', 'dialog');
  layer.setAttribute('aria-label', 'Pick a spot');
  layer.append(h(d, 'p', 'li-pin-hint', 'Click the spot you mean. Esc cancels.'));
  layer.tabIndex = -1;
  d.body.append(layer);
  layer.focus();
  return new Promise((done) => {
    const end = (v) => { layer.remove(); d.removeEventListener('keydown', key, true); done(v); };
    const key = (e) => { if (e.key === 'Escape') { e.preventDefault(); end(null); } };
    d.addEventListener('keydown', key, true);
    layer.addEventListener('click', (e) => {
      layer.hidden = true;
      const target = d.elementFromPoint?.(e.clientX, e.clientY) || d.body;
      end(anchorOf(target, e.clientX + w.scrollX, e.clientY + w.scrollY, w));
    });
  });
}

/** A marker at the anchor's current place (CSSOM custom properties, no style attribute). */
export function mark(a, w = window) {
  const d = w.document;
  const m = h(d, 'span', 'li-pin-mark');
  m.setAttribute('aria-hidden', 'true');
  const p = spot(a, w);
  m.style.setProperty('--li-pin-x', `${Math.round(p.x)}px`);
  m.style.setProperty('--li-pin-y', `${Math.round(p.y)}px`);
  d.body.append(m);
  return m;
}

function hidden(form, name, value) {
  let i = form.querySelector(`input[type=hidden][name="${name}"]`);
  if (!i) {
    i = form.ownerDocument.createElement('input');
    i.type = 'hidden';
    i.name = name;
    form.append(i);
  }
  i.value = String(value);
}

export default async function sheet(el, opener, cap, w = window, form = () => import('./report-form.js')) {
  if (el.dataset.picking) return null;
  adopt(w.document);
  el.dataset.picking = '1';
  opener.setAttribute('aria-pressed', 'true');
  const a = await pick(w);
  delete el.dataset.picking;
  opener.setAttribute('aria-pressed', 'false');
  if (!a) return null;
  el.querySelector('.li-pin-mark')?.remove();
  el.append(mark(a, w));
  let box = el.querySelector('.li-pin-sheet');
  if (!box) {
    const d = w.document;
    box = h(d, 'div', 'li-pin-sheet');
    const close = h(d, 'button', 'li-pin-close', 'Close');
    close.type = 'button';
    box.append(close);
    el.append(box);
    const m = await form();
    const ready = m.default(box, close);
    zone(box.querySelector('input[type=file]'));
    close.addEventListener('click', () => {
      box.hidden = true;
      el.querySelector('.li-pin-mark')?.remove();
      box.querySelector('.li-report-panel').hidden = false;
    });
    close.addEventListener('click', () => {
      box.hidden = true;
      el.querySelector('.li-pin-mark')?.remove();
      box.querySelector('.li-report-panel').hidden = false;
    });
    const f = box.querySelector('form');
    const list = h(d, 'ul', 'li-pin-review');
    list.setAttribute('aria-label', 'Also sent: page errors and failed requests (remove any)');
    f.querySelector('button[type=submit]').before(list);
    box.addEventListener('submit', () => {
      const body = f.elements.body;
      const room = BODY_MAX - body.value.length - 24;
      const extra = cap.payload().slice(0, Math.max(0, room));
      if (extra) body.value += `\n\n--- page details ---\n${extra}`;
      cap.clear();
      review(list, cap);
    }, true);
    box.lilithReady = ready;
  }
  const f = box.querySelector('form');
  for (const k of FIELDS) hidden(f, k, a[k]);
  review(box.querySelector('.li-pin-review'), cap);
  box.hidden = false;
  return a;
}
