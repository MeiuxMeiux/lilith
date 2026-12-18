// REL-13d product box (happy-dom): six faces once (same-origin art, gradients and the label
// where art is pending), drag and arrow keys turn it, the idle turn stops at the first touch
// and never runs under reduced motion.
import { beforeEach, describe, expect, it } from 'vitest';
import productBox, { faces, turn } from '../product-box.js';
import { limits } from './limits.js';

let reduce;
const serve = (attr = '') => {
  document.body.innerHTML = `<div data-island="product-box"${attr}><p>Linux installers today.</p></div>`;
  return document.querySelector('[data-island]');
};
beforeEach(() => {
  reduce = false;
  localStorage.clear();
  document.adoptedStyleSheets = [];
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
});
const angles = (el) => ['--pb-rx', '--pb-ry'].map((k) => el.querySelector('.pb-box').style.getPropertyValue(k));
const ptr = (type, x, y) => Object.assign(new Event(type), { clientX: x, clientY: y, pointerId: 1 });

describe('product box', () => {
  it('builds six faces once, keeping the served text', () => {
    const el = serve(' data-label="Nocturne" data-faces="/box/front.avif https://x.test/b.png"');
    productBox(el);
    expect(productBox(el)).toBeNull();
    expect(el.querySelectorAll('.pb-face').length).toBe(6);
    expect([...el.querySelectorAll('img')].map((i) => i.getAttribute('src'))).toEqual(['/box/front.avif']);
    expect(el.querySelector('.pb-left').textContent).toBe('Nocturne');
    const stage = el.querySelector('.pb-stage');
    expect(stage.tabIndex).toBe(0);
    expect(stage.getAttribute('aria-label')).toMatch(/^Nocturne box\. .*arrow keys/);
    expect(el.textContent).toContain('Linux installers today.');
    expect(faces('').every((f) => f === null)).toBe(true);
  });

  it('drag and arrow keys turn it; tilt is held to 60 degrees', () => {
    const el = serve();
    productBox(el);
    const stage = el.querySelector('.pb-stage');
    stage.dispatchEvent(ptr('pointerdown', 100, 100));
    stage.dispatchEvent(ptr('pointermove', 140, 100));
    expect(angles(el)).toEqual(['-12deg', '-12deg']);
    stage.dispatchEvent(ptr('pointerup', 140, 100));
    stage.dispatchEvent(ptr('pointermove', 400, 100));
    expect(angles(el)[1]).toBe('-12deg'); // no drag without a press
    stage.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
    expect(angles(el)[1]).toBe('3deg');
    expect(turn([0, 0], 0, -1000)[0]).toBe(60);
  });

  it('idle turn until the first touch; none under reduced motion', () => {
    const el = serve();
    productBox(el);
    expect(el.classList.contains('pb-spin')).toBe(true);
    el.querySelector('.pb-stage').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp' }));
    expect(el.classList.contains('pb-spin')).toBe(false);
    reduce = true;
    const still = serve();
    productBox(still);
    expect(still.classList.contains('pb-spin')).toBe(false);
  });

  it('meets the hard limits', () => limits('product-box.js'));
});
