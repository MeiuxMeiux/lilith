// Marquee ticker: the island's first child is the track; its items are cloned once (aria-hidden,
// inert) so a -50% transform loops seamlessly. Pauses on hover and focus (CSS) and off-screen
// (class). Off or reduced motion: no clone, no animation, the served line stays still.
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

export const CSS = '.li-mq{overflow:hidden}.li-mq>.li-mq-t{display:flex;width:max-content;' +
  'animation:li-mq calc(var(--li-mq-s,40) * 1s / var(--li-ms,1)) linear infinite}' +
  '.li-mq-t>*{padding-inline-end:var(--li-space-6,2rem)}' +
  '.li-mq:hover>.li-mq-t,.li-mq:focus-within>.li-mq-t,.li-mq.li-pz>.li-mq-t{animation-play-state:paused}' +
  '@keyframes li-mq{to{transform:translate3d(-50%,0,0)}}';

export default function marquee(el) {
  const track = el.firstElementChild;
  if (!track || !track.children.length) return null;
  let clones = [];
  let stopV = null;
  const off = () => {
    stopV?.();
    stopV = null;
    for (const c of clones) c.remove();
    clones = [];
    el.classList.remove('li-mq', 'li-pz');
    track.classList.remove('li-mq-t');
  };
  const stopL = watchLevel(el, (lvl, scale) => {
    if (lvl === 'off') return off();
    adopt('marquee', CSS);
    el.style.setProperty('--li-ms', String(scale));
    if (clones.length) return;
    for (const it of [...track.children]) {
      const c = it.cloneNode(true);
      c.setAttribute('aria-hidden', 'true');
      c.inert = true;
      clones.push(c);
    }
    track.append(...clones);
    el.classList.add('li-mq', 'li-pz');
    track.classList.add('li-mq-t');
    stopV = observe(el, (v) => el.classList.toggle('li-pz', !v));
  });
  return () => {
    stopL();
    off();
  };
}
