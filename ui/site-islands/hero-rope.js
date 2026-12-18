// DD-47 hero rope: a plugin block {kind:"plugin", name:"hero-rope", text} serves
// <div data-island="hero-rope"><p>text</p></div>. The island adds a street scene (inline SVG,
// no images): two jump ropes turning over a bus. The bus is a button: tap, Enter or Space makes
// it hop and counts jumps in a polite live region. Pointer x across the scene (or device tilt)
// sets rope speed. Level off / reduced motion: still ropes, no roll-in, no hop, taps still count.
// The sheet gives the box 2:1 in any skin; a skin that reserves it too ([data-island=hero-rope]
// aspect-ratio) shifts nothing on hydration.
import { observe } from '../kit/motion/observe.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

const NS = 'http://www.w3.org/2000/svg';
export const CSS = '.hr-on{position:relative;display:grid;aspect-ratio:2/1;min-block-size:9rem}.hr-svg{position:absolute;inset:0;inline-size:100%;block-size:100%}' +
  '.hr-rope{fill:none;stroke:var(--hr-rope,var(--li-accent,#f5c400));stroke-width:5;stroke-linecap:round}' +
  '.hr-rope2{stroke:var(--hr-rope2,var(--li-link,#e0218a))}.hr-turn{transform-box:view-box;transform-origin:50% 62%}' +
  '.hr-body{fill:var(--hr-bus,var(--li-accent,#f5c400));stroke:var(--li-fg,#111);stroke-width:3}' +
  '.hr-win{fill:var(--hr-win,#7fd3ff);stroke:var(--li-fg,#111);stroke-width:2}.hr-wheel{fill:var(--li-fg,#111)}' +
  '.hr-bus{all:unset;position:absolute;inset:38% 30% 6% 30%;cursor:pointer;border-radius:1rem}' +
  '.hr-bus:focus-visible{outline:3px solid var(--li-link,#e0218a);outline-offset:4px}' +
  '.hr-count{position:absolute;inset-block-start:.5rem;inset-inline-end:.75rem;margin:0;font-weight:800}' +
  '.hr-on>p:not(.hr-count){position:absolute;inset-inline:0;inset-block-end:0;margin:0;text-align:center}' +
  '.hr-on>p{pointer-events:none}';

const el$ = (tag, attrs = {}, parent = null) => {
  const n = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
  parent?.append(n);
  return n;
};

/** Rope speed (playbackRate) from a 0..1 position: slow at the edges, fast in the middle. */
export const rate = (x) => 0.5 + 1.5 * (1 - Math.min(1, Math.abs(Math.max(0, Math.min(1, x)) - 0.5) * 2));

/** Words for the live region after n jumps. */
export const said = (n) => (n % 10 === 0 ? `Double dutch! ${n} jumps` : `${n} ${n === 1 ? 'jump' : 'jumps'}`);

/** The scene: svg (ropes + bus art), the rope groups and the bus group. */
export function scene() {
  const svg = el$('svg', { viewBox: '0 0 400 200', class: 'hr-svg', 'aria-hidden': 'true', focusable: 'false' });
  const ropes = [0, 1].map((i) => {
    const g = el$('g', { class: 'hr-turn' }, svg);
    const y = 124 + i * 6;
    el$('path', { class: `hr-rope${i ? ' hr-rope2' : ''}`, d: `M30 ${y} Q200 ${i ? 6 : 0} 370 ${y}` }, g);
    return g;
  });
  const bus = el$('g', { class: 'hr-busart' }, svg);
  el$('rect', { class: 'hr-body', x: 130, y: 96, width: 140, height: 70, rx: 14 }, bus);
  for (let i = 0; i < 4; i++) el$('rect', { class: 'hr-win', x: 140 + i * 31, y: 106, width: 24, height: 22, rx: 4 }, bus);
  for (const cx of [160, 240]) el$('circle', { class: 'hr-wheel', cx, cy: 168, r: 13 }, bus);
  return { svg, ropes, bus };
}

export default function heroRope(el) {
  if (el.querySelector('.hr-svg')) return null;
  const { svg, ropes, bus } = scene();
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'hr-bus';
  btn.setAttribute('aria-label', 'Make the bus hop');
  const out = document.createElement('p');
  out.className = 'hr-count';
  out.setAttribute('aria-live', 'polite');
  el.classList.add('hr-on');
  el.prepend(svg, btn, out);
  let n = 0;
  let anims = [];
  let moving = false;
  let seen = false;
  const play = (on) => anims.forEach((a) => (on ? a.play() : a.pause()));
  const speed = (r) => anims.forEach((a) => (a.playbackRate = r));
  const stopAll = () => (anims.forEach((a) => a.cancel()), (anims = []));
  const hop = () => {
    out.textContent = said(++n);
    if (moving) bus.animate?.([{ transform: 'none' }, { transform: 'translateY(-34px)' }, { transform: 'none' }], { duration: 420, easing: 'cubic-bezier(.3,1.6,.5,1)' });
  };
  btn.addEventListener('click', hop);
  btn.addEventListener('focus', () => el.scrollIntoView?.({ block: 'nearest' })); // a Tab stop is always on screen
  const move = (e) => {
    const r = el.getBoundingClientRect();
    if (r.width) speed(rate((e.clientX - r.left) / r.width));
  };
  const tilt = (e) => typeof e.gamma === 'number' && speed(rate((e.gamma + 45) / 90));
  const on = () => {
    if (anims.length || !svg.animate) return;
    anims = ropes.map((g, i) => g.animate([{ transform: 'scaleY(1)' }, { transform: 'scaleY(-1)' }, { transform: 'scaleY(1)' }],
      { duration: 1100, iterations: Infinity, delay: i * -550, easing: 'ease-in-out' }));
    if (!seen) bus.animate?.([{ transform: 'translateX(-320px)' }, { transform: 'none' }], { duration: 900, easing: 'cubic-bezier(.2,.9,.3,1.15)' });
    seen = true;
  };
  const stopV = observe(el, (v) => moving && (v ? (on(), play(true)) : play(false)));
  const stopL = watchLevel(el, (lvl) => {
    adopt('hero-rope', CSS);
    moving = lvl !== 'off';
    if (!moving) {
      stopAll();
      el.removeEventListener('pointermove', move);
      globalThis.removeEventListener?.('deviceorientation', tilt);
      return;
    }
    on();
    el.addEventListener('pointermove', move);
    if (lvl === 'full') globalThis.addEventListener?.('deviceorientation', tilt);
  });
  return () => {
    stopV();
    stopL();
    stopAll();
    globalThis.removeEventListener?.('deviceorientation', tilt);
  };
}
