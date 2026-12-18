// DD-47 hero rope (happy-dom): the scene mounts once beside the served text, taps count in a
// polite live region, rope speed follows the pointer, and reduced motion starts no animation.
import { beforeEach, describe, expect, it } from 'vitest';
import heroRope, { rate, said } from '../hero-rope.js';

let reduce;
let started;
beforeEach(() => {
  reduce = false;
  started = 0;
  localStorage.clear();
  document.adoptedStyleSheets = [];
  document.body.innerHTML = '<div data-island="hero-rope"><p>Tap the bus.</p></div>';
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = class { observe() {} unobserve() {} disconnect() {} };
  Element.prototype.animate = function () {
    started++;
    return { play() {}, pause() {}, cancel() {}, playbackRate: 1 };
  };
});
const host = () => document.querySelector('[data-island]');

describe('hero rope', () => {
  it('mounts the scene once and keeps the served text', () => {
    heroRope(host());
    expect(heroRope(host())).toBeNull();
    expect(host().querySelectorAll('svg').length).toBe(1);
    expect(host().querySelector('svg').getAttribute('aria-hidden')).toBe('true');
    expect(host().textContent).toContain('Tap the bus.');
    expect(document.adoptedStyleSheets.length).toBe(1);
  });

  it('a tap counts jumps in a polite live region', () => {
    heroRope(host());
    const btn = host().querySelector('button.hr-bus');
    expect(btn.getAttribute('aria-label')).toMatch(/hop/);
    btn.click();
    btn.click();
    const out = host().querySelector('.hr-count');
    expect(out.getAttribute('aria-live')).toBe('polite');
    expect(out.textContent).toBe('2 jumps');
    let seen = 0;
    host().scrollIntoView = () => seen++;
    btn.dispatchEvent(new Event('focus'));
    expect(seen).toBe(1);
  });

  it('turns ropes and rolls the bus in; reduced motion starts nothing but still counts', () => {
    heroRope(host());
    expect(started).toBe(3); // two ropes + roll-in
    document.body.innerHTML = '<div data-island="hero-rope"><p>x</p></div>';
    started = 0;
    reduce = true;
    heroRope(host());
    host().querySelector('button').click();
    expect(started).toBe(0);
    expect(host().querySelector('.hr-count').textContent).toBe('1 jump');
  });

  it('speed: fastest in the middle, clamped at the edges; every tenth jump cheers', () => {
    expect(rate(0.5)).toBe(2);
    expect(rate(0)).toBe(0.5);
    expect(rate(-3)).toBe(0.5);
    expect(rate(9)).toBe(0.5);
    expect(said(10)).toMatch(/Double dutch! 10/);
  });
});
