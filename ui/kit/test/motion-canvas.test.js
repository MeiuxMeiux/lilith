import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import '../motion/Motion.svelte';
import { $, cleanup, mount, settle } from './helpers.js';
import { MAX_DPR, MAX_PARTICLES } from '../motion/gate.js';

let ios;
let raf;
beforeEach(() => {
  ios = []; raf = { live: 0 };
  window.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = class {
    constructor(cb) { this.cb = cb; ios.push(this); }
    observe() {} disconnect() {}
  };
  globalThis.requestAnimationFrame = (f) => { raf.live++; raf.f = f; return raf.live; };
  globalThis.cancelAnimationFrame = () => { raf.live = 0; };
  HTMLCanvasElement.prototype.getContext = () => ({
    clearRect() {}, beginPath() {}, arc() {}, fill() {},
  });
});
afterEach(cleanup);
const see = async (v) => { ios.forEach((i) => i.cb([{ isIntersecting: v }])); await settle(); };

describe('li-motion particle-field', () => {
  it('rAF loop runs only while on-screen', async () => {
    const m = await mount('<li-motion preset="particle-field"></li-motion>');
    expect(raf.live).toBe(0);
    await see(true);
    expect(raf.live).toBeGreaterThan(0);
    await see(false);
    expect(raf.live).toBe(0);
  });

  it('caps particle count and device pixel ratio', async () => {
    globalThis.devicePixelRatio = 5;
    const m = await mount('<li-motion preset="particle-field" count="9999"></li-motion>');
    const c = $(m, 'canvas');
    expect(c.width).toBeLessThanOrEqual(300 * MAX_DPR);
    const { field } = await import('../motion/particles.js');
    expect(field(c, { count: 9999, scale: 2 }).count).toBe(MAX_PARTICLES);
    globalThis.devicePixelRatio = 1;
  });
});
