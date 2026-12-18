// DS-08 motion islands (happy-dom): reduced motion = nothing running or hidden; off-screen =
// paused; opacity/transform only (no layout shift); one shared observer; the level switch.
import { beforeEach, describe, expect, it } from 'vitest';
import { observers, reset } from '../../kit/motion/observe.js';
import reveal, { CSS as RV, itemsOf } from '../motion-reveal.js';
import marquee, { CSS as MQ } from '../motion-marquee.js';
import scroll, { progress } from '../motion-scroll.js';
import sheen from '../motion-sheen.js';
import ambient from '../motion-ambient.js';
import level from '../motion-level.js';

let ios, raf, reduce;
const seen = (el, v) => ios[0].cb([{ target: el, isIntersecting: v }]);
beforeEach(() => {
  document.body.innerHTML = '';
  localStorage.clear();
  reset();
  ios = [];
  raf = 0;
  reduce = false;
  window.matchMedia = (q) => ({ matches: q.includes('reduce') ? reduce : true,
    addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = class {
    constructor(cb) { this.cb = cb; this.els = new Set(); ios.push(this); }
    observe(el) { this.els.add(el); } unobserve(el) { this.els.delete(el); } disconnect() {}
  };
  globalThis.requestAnimationFrame = () => ++raf;
  globalThis.cancelAnimationFrame = () => {};
  HTMLCanvasElement.prototype.getContext = () => null;
});
const mount = (html) => {
  document.body.innerHTML = html;
  return document.body.firstElementChild;
};
const below = (el) => { el.getBoundingClientRect = () => ({ top: 5000, height: 100, left: 0 }); };

describe('reveal', () => {
  it('arms off-screen items only, reveals on entry, one observer for all', () => {
    const el = mount('<div><p>a</p><p>b</p><p>c</p></div>');
    const [a, b, c] = el.children;
    below(b); below(c);
    reveal(el);
    expect(a.className).toBe('');
    expect(b.classList.contains('li-rv') && c.classList.contains('li-rv')).toBe(true);
    expect(observers()).toBe(1);
    seen(b, true);
    expect(b.classList.contains('li-in')).toBe(true);
    expect(c.classList.contains('li-in')).toBe(false);
  });
  it('marked rows reveal one by one; a child holding rows stays put, other children reveal (DS-80)', () => {
    const el = mount('<main><h1>t</h1><ul><li data-reveal>1</li><li data-reveal>2</li></ul><p>x</p></main>');
    const [h, ul, p] = el.children;
    expect(itemsOf(el)).toEqual([h, ...ul.children, p]);
    [ul, ...ul.children, p].forEach(below);
    reveal(el);
    expect([h.className, ul.className]).toEqual(['', '']);
    expect([...ul.children, p].every((x) => x.classList.contains('li-rv'))).toBe(true);
  });
  it('reduced motion: nothing armed, nothing observed', () => {
    reduce = true;
    const el = mount('<div><p>a</p></div>');
    below(el.firstElementChild);
    reveal(el);
    expect(el.querySelector('.li-rv')).toBeNull();
    expect(observers()).toBe(0);
  });
  it('animates only opacity and transform (no layout shift)', () => {
    for (const css of [RV, MQ]) {
      const props = [...css.matchAll(/transition:([^}]+)/g)].flatMap(([, v]) =>
        v.split(/,(?![^(]*\))/).map((t) => t.trim().split(' ')[0]));
      for (const p of props) expect(['opacity', 'transform']).toContain(p);
      expect(css).not.toMatch(/@keyframes[^{]+\{[^}]*\b(width|height|top|left|margin)\b/);
    }
  });
});

describe('marquee', () => {
  it('clones items inert, pauses off-screen', () => {
    const el = mount('<div><ul><li>one</li><li>two</li></ul></div>');
    marquee(el);
    const lis = el.querySelectorAll('li');
    expect(lis.length).toBe(4);
    expect(lis[2].getAttribute('aria-hidden')).toBe('true');
    expect(el.classList.contains('li-pz')).toBe(true); // paused until seen
    seen(el, true);
    expect(el.classList.contains('li-pz')).toBe(false);
    seen(el, false);
    expect(el.classList.contains('li-pz')).toBe(true);
  });
  it('reduced motion: no clone, no animation class', () => {
    reduce = true;
    const el = mount('<div><ul><li>one</li></ul></div>');
    marquee(el);
    expect(el.querySelectorAll('li').length).toBe(1);
    expect(el.classList.contains('li-mq')).toBe(false);
  });
});

describe('scroll-linked', () => {
  it('progress is clamped 0..1', () => {
    expect(progress({ top: 1000, height: 100 }, 800)).toBe(0);
    expect(progress({ top: -1000, height: 100 }, 800)).toBe(1);
    expect(progress({ top: 350, height: 100 }, 800)).toBe(0.5);
  });
  it('no frames off-screen; reduced = held mid frame', () => {
    const el = mount('<div><i data-spin></i></div>');
    scroll(el);
    dispatchEvent(new Event('scroll'));
    expect(raf).toBe(0);
    seen(el, true);
    expect(raf).toBe(1);
    reduce = true;
    const el2 = mount('<div></div>');
    scroll(el2);
    expect(el2.style.getPropertyValue('--li-progress')).toBe('0.5');
  });
});

describe('sheen, ambient, level', () => {
  it('sheen: no class or listener at reduced motion', () => {
    reduce = true;
    const el = mount('<div><a>x</a></div>');
    sheen(el);
    expect(el.querySelector('.li-sh')).toBeNull();
  });
  it('ambient: canvas only when allowed; stopped off-screen', () => {
    const el = mount('<div data-count="10"><p>hi</p></div>');
    ambient(el);
    const c = el.querySelector('canvas');
    expect(c.getAttribute('aria-hidden')).toBe('true');
    seen(el, false);
    expect(raf).toBe(0);
    reduce = true;
    const el2 = mount('<div></div>');
    ambient(el2);
    expect(el2.querySelector('canvas')).toBeNull();
  });
  it('level: three li buttons, choice stored, live islands follow', () => {
    const box = mount('<div><div id="l"></div><div id="m"><ul><li>a</li></ul></div></div>');
    level(box.querySelector('#l'));
    marquee(box.querySelector('#m'));
    const bs = box.querySelectorAll('#l button');
    expect([...bs].map((b) => b.dataset.level)).toEqual(['full', 'calm', 'off']);
    expect(box.querySelector('input')).toBeNull();
    bs[2].click();
    expect(localStorage.getItem('li-motion')).toBe('off');
    expect(bs[2].getAttribute('aria-pressed')).toBe('true');
    expect(box.querySelectorAll('#m li').length).toBe(1); // marquee dropped its clones
  });
});
