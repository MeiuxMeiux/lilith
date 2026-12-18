// Hover light: a pointer-follow sheen on the island's [data-sheen] items (else its children).
// Only CSS vars move (--li-mx/--li-my, batched to one rAF); a ::after layer paints it. Fine
// pointers only; off or reduced: no listener, the static hover state stays.
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const CSS = '.li-sh{position:relative;isolation:isolate}.li-sh::after{content:"";position:absolute;' +
  'inset:0;border-radius:inherit;pointer-events:none;opacity:0;transition:opacity var(--li-motion-fast,160ms);' +
  'background:radial-gradient(circle at var(--li-mx,50%) var(--li-my,50%),' +
  'color-mix(in srgb,var(--li-accent) 22%,transparent),transparent 60%)}.li-sh:hover::after{opacity:1}';

const fine = () => globalThis.matchMedia?.('(pointer: fine)')?.matches !== false;

export default function sheen(el) {
  const marked = [...el.querySelectorAll('[data-sheen]')];
  const items = marked.length ? marked : [...el.children];
  let id = 0;
  let at = null;
  const paint = () => {
    id = 0;
    const it = items.find((x) => x.contains(at.target));
    if (!it) return;
    const r = it.getBoundingClientRect();
    it.style.setProperty('--li-mx', `${Math.round(at.clientX - r.left)}px`);
    it.style.setProperty('--li-my', `${Math.round(at.clientY - r.top)}px`);
  };
  const move = (e) => {
    at = e;
    id ||= requestAnimationFrame(paint);
  };
  let on = false;
  const set = (v) => {
    if (v === on) return;
    on = v;
    for (const it of items) it.classList.toggle('li-sh', v);
    if (v) el.addEventListener('pointermove', move);
    else el.removeEventListener('pointermove', move);
  };
  const stopL = watchLevel(el, (lvl) => {
    if (lvl !== 'off' && fine()) adopt('sheen', CSS);
    set(lvl !== 'off' && fine());
  });
  return () => {
    stopL();
    set(false);
  };
}
