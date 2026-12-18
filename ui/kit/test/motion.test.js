import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../motion/Motion.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

let ios;
let raf;
beforeEach(() => {
  ios = [];
  raf = { live: 0 };
  globalThis.IntersectionObserver = class {
    constructor(cb) { this.cb = cb; ios.push(this); }
    observe() {} disconnect() {}
    show(v) { this.cb([{ isIntersecting: v }]); }
  };
  globalThis.requestAnimationFrame = (f) => { raf.live++; raf.f = f; return raf.live; };
  globalThis.cancelAnimationFrame = () => { raf.live = 0; };
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });
const reduce = (on) => (window.matchMedia = () => ({ matches: on, addEventListener() {}, removeEventListener() {} }));
const see = async (v) => { ios.forEach((i) => i.show(v)); await settle(); };
const PRESETS = ['reveal', 'typewriter', 'shimmer', 'gradient-drift', 'parallax', 'particle-field'];

describe('li-motion', () => {
  it.each(PRESETS)('%s: reduced motion renders the static final state, no rAF loop', async (p) => {
    reduce(true);
    const m = await mount(`<li-motion preset="${p}" text="Hello world">Hello world</li-motion>`);
    await see(true);
    const root = $(m, '.root');
    expect(root.classList.contains('static')).toBe(true);
    expect(root.classList.contains('arm')).toBe(false);
    expect(raf.live).toBe(0);
    expect($(m, 'canvas')).toBeNull();
    if (p === 'typewriter') expect($(m, '.typed').textContent).toBe('Hello world');
  });

  it.each(PRESETS)('%s: motion=none is static too', async (p) => {
    reduce(false);
    const m = await mount(`<li-motion preset="${p}" motion="none" text="Hi">Hi</li-motion>`);
    await see(true);
    expect($(m, '.root').classList.contains('static')).toBe(true);
    expect(raf.live).toBe(0);
  });

  it('typewriter reserves the full box and hides visuals from AT while typing', async () => {
    reduce(false);
    const m = await mount('<li-motion preset="typewriter" text="Nocturne"></li-motion>');
    const root = $(m, '.root');
    expect(root.getAttribute('aria-label')).toBe('Nocturne');
    expect($(m, '.ghost').textContent).toBe('Nocturne');
    expect($(m, '.typed').getAttribute('aria-hidden')).toBe('true');
    await see(true);
    raf.f(1000); raf.f(1500);
    await settle();
    expect($(m, '.typed').textContent.length).toBeGreaterThan(0);
    expect($(m, '.ghost').textContent).toBe('Nocturne');
  });

  it('level comes from the skin preset ancestor; lively scales up', async () => {
    reduce(false);
    const w = document.createElement('div');
    w.setAttribute('data-li-motion', 'lively');
    w.innerHTML = '<li-motion preset="shimmer">x</li-motion>';
    document.body.append(w);
    await settle();
    expect($(w.firstElementChild, '.root').classList.contains('lvl-lively')).toBe(true);
  });

  it('shimmer layers: animation is gated by the paused class off-screen', async () => {
    reduce(false);
    const m = await mount('<li-motion preset="shimmer">x</li-motion>');
    expect($(m, '.root').classList.contains('paused')).toBe(true);
    await see(true);
    expect($(m, '.root').classList.contains('paused')).toBe(false);
    await see(false);
    expect($(m, '.root').classList.contains('paused')).toBe(true);
  });

  it('reveal arms hidden then reveals once on first intersect', async () => {
    reduce(false);
    const m = await mount('<li-motion preset="reveal">x</li-motion>');
    expect($(m, '.root').classList.contains('arm')).toBe(true);
    expect($(m, '.root').classList.contains('in')).toBe(false);
    await see(true);
    await see(false);
    expect($(m, '.root').classList.contains('in')).toBe(true);
  });

  it('no inline style element or attribute is written', async () => {
    reduce(false);
    const m = await mount('<li-motion preset="gradient-drift">x</li-motion>');
    expect(m.shadowRoot.querySelector('style, [style]')).toBeNull();
  });
});
