// REL-13b faces fan: a plugin block {kind:"plugin", name:"faces-fan", text} serves
// <div data-island="faces-fan"><p>text</p></div>. The island adds five tilted panes (a 3D fan)
// that flatten into a row as the section scrolls into view. Data attributes only:
// data-faces="Site=/shots/site.avif|Portal|Admin=/shots/admin.avif|..." (label, optional
// same-origin screenshot; a pane without one is a placeholder gradient). Default labels: the five
// faces of a product. Narrow screens (<= 40rem) stack the panes: no transform, no overflow.
// Level off (reduced motion) = the flat row at once; calm = flatten once; full = follows scroll.
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const DEFAULT = ['Site', 'Portal', 'Admin', 'Desktop', 'Installer'];
export const CSS = '.ff-on{display:grid;gap:1rem;overflow-x:clip}' +
  '.ff-fan{list-style:none;margin:0;padding:0;display:grid;gap:1rem;grid-template-columns:repeat(var(--ff-n),minmax(0,1fr));' +
  'perspective:70rem;--ff-t:1}' +
  '.ff-pane{margin:0;min-inline-size:0;transform-origin:50% 100%;transform:translateX(calc(var(--ff-t)*var(--ff-o)*-45%))' +
  ' rotateY(calc(var(--ff-t)*var(--ff-o)*-18deg)) rotateZ(calc(var(--ff-t)*var(--ff-o)*4deg));' +
  'transition:transform .6s cubic-bezier(.2,.8,.2,1)}' +
  '.ff-pane figure{margin:0;display:grid;gap:.5rem}' +
  '.ff-shot{aspect-ratio:10/16;border-radius:var(--li-radius);border:1px solid var(--li-border);overflow:clip;' +
  'background:linear-gradient(160deg,var(--li-surface),color-mix(in srgb,var(--li-accent) 35%,var(--li-bg)))}' +
  '.ff-shot img{inline-size:100%;block-size:100%;object-fit:cover;display:block}' +
  '.ff-pane figcaption{text-align:center;color:var(--li-fg)}' +
  '.ff-still .ff-pane{transition:none}' +
  '@media (max-width:40rem){.ff-fan{grid-template-columns:minmax(0,1fr)}.ff-pane{transform:none}' +
  '.ff-shot{aspect-ratio:16/10}}';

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
  ul.style.setProperty('--ff-n', String(list.length));
  const mid = (list.length - 1) / 2;
  list.forEach(({ label, shot }, i) => {
    const li = document.createElement('li');
    li.className = 'ff-pane';
    li.style.setProperty('--ff-o', String(i - mid));
    const fig = document.createElement('figure');
    const box = document.createElement('div');
    box.className = 'ff-shot';
    if (shot) box.append(Object.assign(document.createElement('img'), { src: shot, alt: `${label} screenshot`, loading: 'lazy', decoding: 'async' }));
    const cap = document.createElement('figcaption');
    cap.textContent = label;
    fig.append(box, cap);
    li.append(fig);
    ul.append(li);
  });
  return ul;
}

export default function facesFan(el) {
  if (el.querySelector('.ff-fan')) return null;
  adopt('faces-fan', CSS);
  const ul = fan(faces(el.dataset.faces));
  el.classList.add('ff-on');
  el.append(ul);
  const t = (v) => ul.style.setProperty('--ff-t', v.toFixed(3));
  let level = 'off';
  let queued = false;
  const follow = () => {
    if (queued) return;
    queued = true;
    (globalThis.requestAnimationFrame || ((f) => f()))(() => {
      queued = false;
      t(fanned(el.getBoundingClientRect().top, globalThis.innerHeight || 1));
    });
  };
  let shown = false;
  const apply = () => {
    globalThis.removeEventListener?.('scroll', follow);
    el.classList.toggle('ff-still', level === 'off');
    if (level === 'off') return t(0);
    if (!shown) return t(1);
    if (level === 'calm') return t(0);
    globalThis.addEventListener?.('scroll', follow, { passive: true });
    follow();
  };
  const stopV = observe(el, (v) => ((shown = v), apply()));
  const stopL = watchLevel(el, (l) => ((level = l), apply()));
  return () => {
    stopV();
    stopL();
    globalThis.removeEventListener?.('scroll', follow);
  };
}
