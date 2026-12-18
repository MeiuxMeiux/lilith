// Ambient layer: the kit particle field (capped count and DPR) as an aria-hidden canvas behind
// the island's content; data-count sets density, scaled by level. Runs only on screen; off,
// reduced motion or a low-power device: no canvas, the flavor's static backdrop stays.
import { field } from '../kit/motion/particles.js';
import { observe } from '../kit/motion/observe.js';
import { lowPower, watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const CSS = '.li-amb{position:relative;isolation:isolate}' +
  '.li-amb>canvas.li-amb-c{position:absolute;inset:0;width:100%;height:100%;z-index:-1;pointer-events:none}';

export default function ambient(el) {
  let canvas = null;
  let f = null;
  let stopV = null;
  const off = () => {
    stopV?.();
    f?.stop();
    canvas?.remove();
    canvas = f = stopV = null;
    el.classList.remove('li-amb');
  };
  const stopL = watchLevel(el, (lvl, scale) => {
    off();
    if (lvl === 'off' || lowPower()) return;
    adopt('ambient', CSS);
    canvas = document.createElement('canvas');
    canvas.className = 'li-amb-c';
    canvas.setAttribute('aria-hidden', 'true');
    el.classList.add('li-amb');
    el.prepend(canvas);
    const accent = () => getComputedStyle(el).getPropertyValue('--li-accent').trim();
    f = field(canvas, { count: Number(el.dataset.count) || 48, scale: scale / 2, color: accent });
    stopV = observe(el, (v) => (v ? f?.start() : f?.stop()));
  });
  return () => {
    stopL();
    off();
  };
}
