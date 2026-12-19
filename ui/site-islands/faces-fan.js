// REL-13b faces fan: a plugin block {kind:"plugin", name:"faces-fan", text} serves
// <div data-island="faces-fan"><p>text</p></div>. The island adds five tilted panes (a 3D fan)
// that flatten into a row as the section scrolls into view. Data attributes only:
// data-faces="Site=/shots/site.avif|Portal|Admin=/shots/admin.avif|..." (label, optional
// same-origin screenshot; a pane without one is a placeholder gradient). Default labels: the five
// faces of a product. Tiles keep the captures' 16:10 (top anchored), wrapping 3 + 2. No data-faces: the island reads GET /shots/faces.json (`just shots faces`
// writes it: {"skins":{"<skin>":{"<label>":"/shots/<face>-<skin>.webp"}}}) and shows the captures
// of the skin the page wears, swapping them when <html data-skin> changes. Narrow screens (<= 40rem): one snap row, thin themed scrollbar.
// Level off (reduced motion) = the flat row at once; calm = flatten once; full = follows scroll.
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const DEFAULT = ['Site', 'Portal', 'Admin', 'Desktop', 'Installer'];
export const MANIFEST = '/shots/faces.json';
export const CSS = '.ff-on{display:grid;gap:1rem;overflow-x:clip}' +
  '.ff-fan{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;justify-content:center;gap:1rem;--ff-t:1}' +
  '.ff-pane{margin:0;min-inline-size:0;flex:0 1 calc((100% - 2rem)/3);transform-origin:50% 100%;' +
  'transform:translateY(calc(var(--ff-t)*var(--ff-a)*1rem)) rotateZ(calc(var(--ff-t)*var(--ff-o)*2deg));' +
  'transition:transform .6s cubic-bezier(.2,.8,.2,1)}' +
  '.ff-pane figure{margin:0;display:grid;gap:.5rem}' +
  '.ff-shot{aspect-ratio:16/10;border-radius:var(--li-radius);border:1px solid var(--li-border);overflow:clip;' +
  'background:linear-gradient(160deg,var(--li-surface),color-mix(in srgb,var(--li-accent) 35%,var(--li-bg)))}' +
  '.ff-shot img{inline-size:100%;block-size:100%;object-fit:cover;object-position:top center;display:block}' +
  '.ff-pane figcaption{text-align:center;color:var(--li-fg)}' +
  '.ff-still .ff-pane{transition:none}' +
  '@media (max-width:40rem){.ff-fan{flex-wrap:nowrap;justify-content:flex-start;overflow-x:auto;' +
  'scroll-snap-type:x mandatory;padding-block-end:.5rem;scrollbar-width:thin;scrollbar-color:var(--li-accent) transparent}' +
  '.ff-pane{flex:0 0 85%;scroll-snap-align:center;transform:none}}';

/** Same-origin image path or null. */
export const src = (s) => (/^\/(?!\/)[\w\-./]+\.(avif|webp|png|jpe?g)$/i.test(s || '') && !s.includes('..') ? s : null);

/** Panes from data-faces: [{label, shot}], at most 7, the five defaults when empty. */
export const faces = (attr) => {
  const list = String(attr || '').split('|').map((x) => x.trim()).filter(Boolean).slice(0, 7).map((x) => {
    const [label, shot] = x.split('=');
    return { label: label.trim().slice(0, 40), shot: src(shot?.trim()) };
  }).filter((f) => f.label);
  return list.length ? list : DEFAULT.map((label) => ({ label, shot: null }));
};

/** Fan amount 1 (fanned) .. 0 (flat) from the section's top edge against the viewport height. */
export const fanned = (top, h) => Math.max(0, Math.min(1, (top - h * 0.25) / (h * 0.5)));

export function fan(list) {
  const ul = document.createElement('ul');
  ul.className = 'ff-fan';
  const mid = (list.length - 1) / 2;
  list.forEach(({ label, shot }, i) => {
    const li = document.createElement('li');
    li.className = 'ff-pane';
    li.style.setProperty('--ff-o', String(i - mid));
    li.style.setProperty('--ff-a', String(Math.abs(i - mid)));
    const fig = document.createElement('figure');
    const box = document.createElement('div');
    box.className = 'ff-shot';
    li.dataset.face = label;
    const cap = document.createElement('figcaption');
    cap.textContent = label;
    fig.append(box, cap);
    li.append(fig);
    ul.append(li);
  });
  show(ul, Object.fromEntries(list.map((f) => [f.label, f.shot])));
  return ul;
}

/** {label: src} for `skin` from a faces.json object (its first skin when `skin` has none). */
export const shotsFor = (m, skin) => {
  const all = m && typeof m.skins === 'object' && m.skins ? m.skins : {};
  const set = all[skin] || all[Object.keys(all)[0]] || {};
  return Object.fromEntries(Object.entries(set).map(([k, v]) => [k, src(v)]).filter(([, v]) => v));
};

/** Put each pane's capture in (or take it out when `map` has none for its label). */
export function show(ul, map) {
  for (const li of ul.children) {
    const label = li.dataset.face;
    const box = li.querySelector('.ff-shot');
    let img = box.querySelector('img');
    if (!map[label]) { img?.remove(); continue; }
    if (!img) box.append((img = Object.assign(document.createElement('img'), { alt: `${label} screenshot`, decoding: 'async' })));
    if (img.getAttribute('src') !== map[label]) img.src = map[label];
  }
}

/** Fetch the manifest; paint the page skin's captures now and on every data-skin change. */
export function follow(el, ul, root = document.documentElement) {
  let mo = null;
  fetch(MANIFEST, { credentials: 'same-origin', headers: { accept: 'application/json' } })
    .then((r) => (r.ok ? r.json() : null)).then((m) => {
      if (!m) return;
      const paint = () => {
        show(ul, shotsFor(m, root.dataset.skin));
        el.dataset.shots = m.skins?.[root.dataset.skin] ? root.dataset.skin : Object.keys(m.skins || {})[0] || '';
      };
      paint();
      mo = new MutationObserver(paint);
      mo.observe(root, { attributes: true, attributeFilter: ['data-skin'] });
    }).catch(() => {}); // gradients stay
  return () => mo?.disconnect();
}

export default function facesFan(el) {
  if (el.querySelector('.ff-fan')) return null;
  adopt('faces-fan', CSS);
  const ul = fan(faces(el.dataset.faces));
  el.classList.add('ff-on');
  el.append(ul);
  const stopS = el.dataset.faces ? () => {} : follow(el, ul);
  const t = (v) => ul.style.setProperty('--ff-t', v.toFixed(3));
  let level = 'off';
  let queued = false;
  const track = () => {
    if (queued) return;
    queued = true;
    (globalThis.requestAnimationFrame || ((f) => f()))(() => {
      queued = false;
      t(fanned(el.getBoundingClientRect().top, globalThis.innerHeight || 1));
    });
  };
  let shown = false;
  const apply = () => {
    globalThis.removeEventListener?.('scroll', track);
    el.classList.toggle('ff-still', level === 'off');
    if (level === 'off') return t(0);
    if (!shown) return t(1);
    if (level === 'calm') return t(0);
    globalThis.addEventListener?.('scroll', track, { passive: true });
    track();
  };
  const stopV = observe(el, (v) => ((shown = v), apply()));
  const stopL = watchLevel(el, (l) => ((level = l), apply()));
  return () => {
    stopV();
    stopL();
    stopS();
    globalThis.removeEventListener?.('scroll', track);
  };
}
