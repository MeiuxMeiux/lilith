// REL-13d product box: a plugin block {kind:"plugin", name:"product-box", text} serves
// <div data-island="product-box"><p>text</p></div>. The island adds a CSS 3D cuboid (no WebGL,
// no three.js) built from six face images; drag it, or focus it and use the arrow keys, to
// turn it. Data attributes only: data-faces="/box/front.avif /box/back.avif /box/left.avif
// /box/right.avif /box/top.avif /box/bottom.avif" (same-origin; a missing face is a gradient)
// and data-label (the name on a placeholder front). Full or calm: a slow idle turn until the
// first touch. No data-faces: GET /box/box.json ({"faces":[six paths in SIDES order],
// "label","size":[w,h,d]}, the owned box art faces) fills the faces and the proportions. Off (reduced motion): a still three-quarter view, turning by hand still works.
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const SIDES = ['front', 'back', 'left', 'right', 'top', 'bottom'];
export const MANIFEST = '/box/box.json';
export const CSS = '.pb-on{display:grid;gap:1rem;justify-items:center}' +
  '.pb-stage{--pb-w:min(12rem,60vw);--pb-h:calc(var(--pb-w)*1.33);--pb-d:calc(var(--pb-w)*.33);' +
  'perspective:60rem;inline-size:calc(var(--pb-w)*1.6);block-size:calc(var(--pb-h)*1.3);display:grid;place-items:center;' +
  'touch-action:none;cursor:grab;border-radius:var(--li-radius)}' +
  '.pb-stage:focus-visible{outline:2px solid var(--li-link)}.pb-stage:active{cursor:grabbing}' +
  '.pb-turn,.pb-box{transform-style:preserve-3d;inline-size:var(--pb-w);block-size:var(--pb-h);position:relative}' +
  '.pb-box{transform:rotateX(var(--pb-rx,-12deg)) rotateY(var(--pb-ry,-32deg));transition:transform .15s ease-out}' +
  '.pb-spin .pb-turn{animation:pb-spin 24s linear infinite}@keyframes pb-spin{to{transform:rotateY(360deg)}}' +
  '.pb-face{position:absolute;inset-inline-start:50%;inset-block-start:50%;margin:0;overflow:clip;backface-visibility:hidden;' +
  'display:grid;place-items:center;border:1px solid var(--li-border);color:var(--li-fg);font-weight:700;' +
  'background:linear-gradient(150deg,color-mix(in srgb,var(--li-accent) 30%,var(--li-surface)),var(--li-bg))}' +
  '.pb-face img{inline-size:100%;block-size:100%;object-fit:cover}' +
  '.pb-front,.pb-back{inline-size:var(--pb-w);block-size:var(--pb-h)}' +
  '.pb-left,.pb-right{inline-size:var(--pb-d);block-size:var(--pb-h)}' +
  '.pb-top,.pb-bottom{inline-size:var(--pb-w);block-size:var(--pb-d)}' +
  '.pb-front{transform:translate(-50%,-50%) translateZ(calc(var(--pb-d)/2))}' +
  '.pb-back{transform:translate(-50%,-50%) rotateY(180deg) translateZ(calc(var(--pb-d)/2))}' +
  '.pb-left{transform:translate(-50%,-50%) rotateY(-90deg) translateZ(calc(var(--pb-w)/2))}' +
  '.pb-right{transform:translate(-50%,-50%) rotateY(90deg) translateZ(calc(var(--pb-w)/2))}' +
  '.pb-top{transform:translate(-50%,-50%) rotateX(90deg) translateZ(calc(var(--pb-h)/2))}' +
  '.pb-bottom{transform:translate(-50%,-50%) rotateX(-90deg) translateZ(calc(var(--pb-h)/2))}';

/** Same-origin image path or null. */
export const src = (s) => (/^\/(?!\/)[\w\-./]+\.(avif|webp|png|jpe?g)$/i.test(s || '') && !s.includes('..') ? s : null);

/** Six face sources from data-faces, in SIDES order, null where art is pending. */
export const faces = (attr) => {
  const list = String(attr || '').split(/\s+/).filter(Boolean).map(src);
  return SIDES.map((_, i) => list[i] || null);
};

/** Next angles after a drag of (dx, dy) px or a key; x tilt is held to +-60 degrees. */
export const turn = ([rx, ry], dx, dy) => [Math.max(-60, Math.min(60, rx - dy * 0.5)), (ry + dx * 0.5) % 360];
export const KEYS = { ArrowLeft: [-30, 0], ArrowRight: [30, 0], ArrowUp: [0, -30], ArrowDown: [0, 30] };

/** Put the face images in (alt '' : the stage carries the label). */
export function fill(box, list) {
  [...box.children].forEach((f, i) => {
    if (!list[i]) return;
    const img = f.querySelector('img') || Object.assign(document.createElement('img'), { alt: '', decoding: 'async' });
    img.src = list[i];
    f.replaceChildren(img);
  });
}

/** Height and depth as multiples of the width, from size [w,h,d]; null when not sane. */
export const ratio = (size) => {
  const [w, h, d] = Array.isArray(size) ? size.map(Number) : [];
  return w > 0 && h / w > 0.2 && h / w < 4 && d / w > 0.02 && d / w < 2 ? [h / w, d / w] : null;
};

export function cuboid(list, label) {
  const box = document.createElement('div');
  box.className = 'pb-box';
  SIDES.forEach((side, i) => {
    const f = document.createElement('figure');
    f.className = `pb-face pb-${side}`;
    if (side === 'front' || side === 'left') f.textContent = label;
    box.append(f);
  });
  fill(box, list);
  return box;
}

export default function productBox(el) {
  if (el.querySelector('.pb-stage')) return null;
  adopt('product-box', CSS);
  const label = (el.dataset.label || 'Lilith').slice(0, 40);
  const box = cuboid(faces(el.dataset.faces), label);
  const spin = document.createElement('div');
  spin.className = 'pb-turn';
  spin.append(box);
  const stage = document.createElement('div');
  stage.className = 'pb-stage';
  stage.tabIndex = 0;
  stage.setAttribute('role', 'img');
  stage.setAttribute('aria-label', `${label} box. Drag, or use the arrow keys, to turn it.`);
  stage.append(spin);
  el.classList.add('pb-on');
  el.prepend(stage);
  if (!el.dataset.faces) {
    fetch(MANIFEST, { credentials: 'same-origin', headers: { accept: 'application/json' } })
      .then((r) => (r.ok ? r.json() : null)).then((m) => {
        if (!m) return;
        fill(box, faces((Array.isArray(m.faces) ? m.faces : []).join(' ')));
        const r = ratio(m.size);
        if (r) stage.style.setProperty('--pb-h', `calc(var(--pb-w)*${r[0].toFixed(3)})`);
        if (r) stage.style.setProperty('--pb-d', `calc(var(--pb-w)*${r[1].toFixed(3)})`);
        el.dataset.art = 'box';
      }).catch(() => {}); // gradients stay
  }
  let at = [-12, -32];
  let from = null;
  const set = (a) => {
    at = a;
    box.style.setProperty('--pb-rx', `${a[0]}deg`);
    box.style.setProperty('--pb-ry', `${a[1]}deg`);
  };
  const touched = () => el.classList.remove('pb-spin');
  stage.addEventListener('pointerdown', (e) => {
    from = [e.clientX, e.clientY];
    touched();
    stage.setPointerCapture?.(e.pointerId);
  });
  stage.addEventListener('pointermove', (e) => {
    if (!from) return;
    set(turn(at, e.clientX - from[0], e.clientY - from[1]));
    from = [e.clientX, e.clientY];
  });
  for (const ev of ['pointerup', 'pointercancel']) stage.addEventListener(ev, () => (from = null));
  stage.addEventListener('keydown', (e) => {
    const k = KEYS[e.key];
    if (!k) return;
    e.preventDefault();
    touched();
    set(turn(at, k[0], k[1]));
  });
  let idle = true;
  stage.addEventListener('pointerdown', () => (idle = false), { once: true });
  stage.addEventListener('keydown', () => (idle = false), { once: true });
  return watchLevel(el, (l) => el.classList.toggle('pb-spin', idle && l !== 'off'));
}
