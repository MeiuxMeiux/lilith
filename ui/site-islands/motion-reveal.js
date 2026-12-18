// Scroll reveal + stagger: the island's [data-reveal] rows and its other children rise and fade
// in once as they enter. Opacity + transform only, so no layout shift; anything already on
// screen at upgrade is never hidden (the LCP is not animated in). Off = all shown, nothing armed.
// Skin preset: --li-stagger is the step, --li-reveal rise | fade (no travel) | none (all shown).
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

const T = 'var(--li-motion-slow,420ms) var(--li-ease-out,ease-out) calc(var(--li-i,0)*var(--li-stagger,70ms))';
export const CSS = `.li-rv{opacity:0;transform:translate3d(0,calc(var(--li-space-4,1rem)*var(--li-ms,1)*var(--li-rv-d,1)),0);` +
  `transition:opacity ${T},transform ${T}}.li-rv.li-in{opacity:1;transform:none}`;

/** The rows marked [data-reveal], plus each direct child that neither is nor holds one, in page order. */
export function itemsOf(el) {
  const marked = [...el.querySelectorAll('[data-reveal]')];
  const rest = [...el.children].filter((c) => !c.matches('[data-reveal]') && !c.querySelector('[data-reveal]'));
  return [...rest, ...marked].sort((a, b) => (a.compareDocumentPosition(b) & 4 ? -1 : 1));
}

export default function reveal(el) {
  const items = itemsOf(el);
  let stops = [];
  const show = () => {
    for (const s of stops) s();
    stops = [];
    for (const it of items) it.classList.add('li-in');
  };
  const stopL = watchLevel(el, (lvl, scale) => {
    const kind = getComputedStyle(el).getPropertyValue('--li-reveal').trim();
    if (lvl === 'off' || kind === 'none') return show();
    if (kind === 'fade') el.style.setProperty('--li-rv-d', '0');
    if (stops.length || items.some((it) => it.classList.contains('li-in'))) return;
    adopt('reveal', CSS);
    el.style.setProperty('--li-ms', String(scale));
    const vh = globalThis.innerHeight || 0;
    let i = 0;
    for (const it of items) {
      if (it.getBoundingClientRect().top < vh) continue; // on screen now: stays as served
      it.style.setProperty('--li-i', String(i++ % 6));
      it.classList.add('li-rv');
      const stop = observe(it, (v) => {
        if (!v) return;
        it.classList.add('li-in');
        stop();
      });
      stops.push(stop);
    }
  });
  return () => {
    stopL();
    show();
  };
}
