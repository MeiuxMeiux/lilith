// Scroll-linked object: sets --li-progress (0..1) on the island as it crosses the viewport;
// flavor CSS maps it to a transform (default: [data-spin] turns once). Scroll is listened to
// only while on screen, one rAF per frame at most. Off or reduced: a held frame at 0.5.
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const CSS = '.li-sc [data-spin]{transform:rotate(calc(var(--li-progress,.5) * 360deg))}';

export function progress(r, vh) {
  const p = (vh - r.top) / (vh + r.height || 1);
  return Math.min(1, Math.max(0, p));
}

export default function scroll(el) {
  adopt('scroll', CSS);
  el.classList.add('li-sc');
  let id = 0;
  let live = false;
  const paint = () => {
    id = 0;
    const p = progress(el.getBoundingClientRect(), globalThis.innerHeight || 1);
    el.style.setProperty('--li-progress', p.toFixed(4));
  };
  const onScroll = () => {
    id ||= requestAnimationFrame(paint);
  };
  const listen = (on) => {
    if (on === live) return;
    live = on;
    if (on) {
      addEventListener('scroll', onScroll, { passive: true });
      onScroll();
    } else {
      removeEventListener('scroll', onScroll);
      if (id) cancelAnimationFrame(id);
      id = 0;
    }
  };
  let stopV = null;
  const stopL = watchLevel(el, (lvl) => {
    stopV?.();
    stopV = null;
    listen(false);
    if (lvl === 'off') el.style.setProperty('--li-progress', '0.5');
    else stopV = observe(el, listen);
  });
  return () => {
    stopL();
    stopV?.();
    listen(false);
  };
}
