// REL-13a depth hero: a plugin block {kind:"plugin", name:"depth-hero", text} serves
// <div data-island="depth-hero"><p>text</p></div>. The island adds a layered scene behind the
// served text: five planes (far to near) on CSS 3D transforms, pointer and scroll parallax, a
// gilt sheen. Data attributes only: data-planes="/a.avif /b.avif ..." (same-origin paths, far
// first); a missing plane is a placeholder gradient, so the scene works before the art exists.
// No data-planes: GET /art/hero.json ({"planes":[paths, far first]}, owned art) fills them.
// Tiers: full = pointer + scroll + sheen; calm = scroll only; off (reduced motion) = still frame.
// A slow device (measured frame time, not user agent) drops full to calm. No WebGL, no canvas.
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const PLANES = 5;
export const MANIFEST = '/art/hero.json';
export const CSS = '.dh-on{position:relative;display:grid;place-items:end start;min-block-size:clamp(16rem,52vw,34rem);' +
  'overflow:clip;isolation:isolate;border-radius:var(--li-radius,.5rem)}' +
  '.dh-scene{position:absolute;inset:0;z-index:-1;perspective:60rem;overflow:clip;--dh-x:0;--dh-y:0;--dh-s:0}' +
  '.dh-plane{position:absolute;inset:-8%;margin:0;transform:translate3d(calc(var(--dh-x)*var(--dh-d)*1rem),' +
  'calc(var(--dh-y)*var(--dh-d)*1rem + var(--dh-s)*var(--dh-d)*-3rem),0) scale(calc(1 + var(--dh-d)*.04))}' +
  '.dh-plane img{inline-size:100%;block-size:100%;object-fit:cover}' +
  '.dh-p0{--dh-d:.2;background:radial-gradient(ellipse at 30% 20%,var(--li-accent) 0,transparent 55%),var(--li-bg)}' +
  '.dh-p1{--dh-d:.45;background:linear-gradient(160deg,transparent 30%,color-mix(in srgb,var(--li-link) 55%,transparent) 100%)}' +
  '.dh-p2{--dh-d:.7;background:radial-gradient(ellipse 40% 60% at 50% 100%,transparent 60%,color-mix(in srgb,var(--li-accent) 40%,transparent) 62%,transparent 66%)}' +
  '.dh-p3{--dh-d:1;background:radial-gradient(ellipse 12% 30% at 62% 92%,color-mix(in srgb,var(--li-bg) 85%,transparent) 0,transparent 100%)}' +
  '.dh-p4{--dh-d:1.4;background:linear-gradient(0deg,var(--li-bg) 0,transparent 35%)}' +
  '.dh-sheen{position:absolute;inset:0;background:linear-gradient(105deg,transparent 40%,' +
  'color-mix(in srgb,var(--li-accent) 30%,transparent) 50%,transparent 60%);background-size:250% 100%;' +
  'background-position:100% 0;mix-blend-mode:screen}' +
  '.dh-move .dh-plane{transition:transform .25s ease-out;will-change:transform}' +
  '.dh-glint .dh-sheen{animation:dh-sheen 7s ease-in-out infinite}' +
  '@keyframes dh-sheen{to{background-position:-150% 0}}' +
  '.dh-on>:not(.dh-scene){position:relative;margin:clamp(1rem,4vw,3rem)}';

/** Same-origin image path or null (no scheme, no //host, no quotes or spaces). */
export const src = (s) => (/^\/(?!\/)[\w\-./]+\.(avif|webp|png|jpe?g)$/i.test(s || '') && !s.includes('..') ? s : null);

/** The plane sources from data-planes: exactly PLANES entries, null where art is pending. */
export const planes = (attr) => {
  const list = String(attr || '').split(/\s+/).filter(Boolean).map(src);
  return Array.from({ length: PLANES }, (_, i) => list[i] || null);
};

/** Effective tier from the site level and the measured frame time (ms, 0 = not measured). */
export const tier = (level, ms = 0) => (level === 'off' ? 'off' : level === 'full' && ms > 22 ? 'calm' : level);

/** The scene: aria-hidden planes (img or gradient) and the sheen. */
export function scene(list) {
  const box = document.createElement('div');
  box.className = 'dh-scene';
  box.setAttribute('aria-hidden', 'true');
  list.forEach((s, i) => {
    const p = document.createElement('figure');
    p.className = `dh-plane dh-p${i}`;
    box.append(p);
  });
  paint(box, list);
  const sheen = document.createElement('div');
  sheen.className = 'dh-sheen';
  box.append(sheen);
  return box;
}

/** Put plane images in where `list` has a source. */
export function paint(box, list) {
  list.forEach((s, i) => {
    const p = box.children[i];
    if (s && p) p.replaceChildren(Object.assign(document.createElement('img'), { src: s, alt: '', decoding: 'async' }));
  });
}

/** Mean frame time over n frames (resolves 0 without rAF). */
export const measure = (n = 20) => new Promise((done) => {
  const raf = globalThis.requestAnimationFrame;
  if (!raf) return done(0);
  let first = 0;
  let k = 0;
  const step = (t) => (k++ === 0 ? (first = t) : 0, k > n ? done((t - first) / n) : raf(step));
  raf(step);
});

export default function depthHero(el) {
  if (el.querySelector('.dh-scene')) return null;
  adopt('depth-hero', CSS);
  const box = scene(planes(el.dataset.planes));
  el.classList.add('dh-on');
  el.prepend(box);
  if (!el.dataset.planes) {
    fetch(MANIFEST, { credentials: 'same-origin', headers: { accept: 'application/json' } })
      .then((r) => (r.ok ? r.json() : null)).then((m) => {
        if (!m || !Array.isArray(m.planes)) return;
        paint(box, planes(m.planes.join(' ')));
        el.dataset.art = 'hero';
      }).catch(() => {}); // gradients stay
  }
  const set = (k, v) => box.style.setProperty(k, v.toFixed(3));
  let level = 'off';
  let ms = 0;
  let shown = false;
  let queued = false;
  const point = (e) => {
    const r = el.getBoundingClientRect();
    if (!r.width) return;
    set('--dh-x', ((e.clientX - r.left) / r.width) * 2 - 1);
    set('--dh-y', ((e.clientY - r.top) / r.height) * 2 - 1);
  };
  const scroll = () => {
    if (queued) return;
    queued = true;
    (globalThis.requestAnimationFrame || ((f) => f()))(() => {
      queued = false;
      const r = el.getBoundingClientRect();
      const h = globalThis.innerHeight || 1;
      set('--dh-s', Math.max(-1, Math.min(1, -r.top / h)));
    });
  };
  const apply = () => {
    const t = tier(level, ms);
    const moving = t !== 'off' && shown;
    el.classList.toggle('dh-move', moving);
    el.classList.toggle('dh-glint', moving && t === 'full');
    el.removeEventListener('pointermove', point);
    globalThis.removeEventListener?.('scroll', scroll);
    if (!moving) return ['--dh-x', '--dh-y', '--dh-s'].forEach((k) => set(k, 0));
    globalThis.addEventListener?.('scroll', scroll, { passive: true });
    if (t === 'full') el.addEventListener('pointermove', point);
  };
  const stopV = observe(el, (v) => ((shown = v), apply()));
  const stopL = watchLevel(el, (l) => {
    level = l;
    apply();
    if (l === 'full' && !ms) measure().then((m) => ((ms = m), apply()));
  });
  return () => {
    stopV();
    stopL();
    level = 'off';
    apply();
  };
}
