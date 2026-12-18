// li-textfx element (happy-dom): reduced motion = final frame, no rAF; real text in the
// DOM; canvas aria-hidden; clock runs only on-screen and stops after a non-loop run.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import '../components/TextFx.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

let ios;
let raf;
let drawn;
let reduce;
beforeEach(() => {
  ios = [];
  raf = { live: 0, calls: 0, f: null };
  drawn = [];
  reduce = false;
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = class {
    constructor(cb) { this.cb = cb; ios.push(this); }
    observe() {} disconnect() {}
  };
  globalThis.requestAnimationFrame = (f) => { raf.calls++; raf.live = 1; raf.f = f; return raf.calls; };
  globalThis.cancelAnimationFrame = () => { raf.live = 0; };
  HTMLCanvasElement.prototype.getContext = function () {
    return {
      measureText: (s) => ({ width: s.length * 10 }),
      clearRect() { drawn.length = 0; },
      fillText(ch) { drawn.push(ch); },
      setTransform() {}, beginPath() {}, arc() {}, fill() {}, drawImage() {},
    };
  };
});
afterEach(cleanup);
const see = async (v) => { ios.forEach((i) => i.cb([{ isIntersecting: v }])); await settle(); };
const step = async (ms) => { const f = raf.f; raf.live = 0; f(ms); await settle(); };

describe('li-textfx', () => {
  it('reduced motion draws the final frame once and schedules no rAF', async () => {
    reduce = true;
    const el = await mount('<li-textfx text="Nocturne" effect="scramble+dust" seed="7"></li-textfx>');
    await see(true);
    expect(raf.calls).toBe(0);
    expect(drawn.join('')).toBe('Nocturne');
  });

  it('keeps the real text in the DOM and hides the canvas from readers', async () => {
    const el = await mount('<li-textfx text="Nocturne" effect="type"></li-textfx>');
    expect($(el, '.text').textContent).toBe('Nocturne');
    expect($(el, 'canvas').getAttribute('aria-hidden')).toBe('true');
    expect($(el, '.root').classList.contains('live')).toBe(true);
  });

  it('falls back to light-DOM text when no text attribute is set', async () => {
    const el = await mount('<li-textfx effect="wipe">Nocturne</li-textfx>');
    expect($(el, '.text').textContent).toBe('Nocturne');
  });

  it('runs only on-screen, then stops on the plain final text', async () => {
    await mount('<li-textfx text="Nocturne" effect="type" duration="200"></li-textfx>');
    expect(raf.live).toBe(0);
    await see(true);
    expect(raf.live).toBe(1);
    await see(false);
    expect(raf.live).toBe(0);
    await see(true);
    await step(1000);
    await step(1100);
    await step(1200);
    expect(raf.live).toBe(0);
    expect(drawn.join('')).toBe('Nocturne');
  });

  it('loop keeps the clock running past the end', async () => {
    await mount('<li-textfx text="Nocturne" effect="glitch" duration="100" loop></li-textfx>');
    await see(true);
    for (let i = 0; i < 6; i++) await step(1000 + i * 100);
    expect(raf.live).toBe(1);
  });

  it('draws through an OffscreenCanvas buffer when one is usable', async () => {
    let blits = 0;
    const real = HTMLCanvasElement.prototype.getContext;
    globalThis.OffscreenCanvas = class { getContext() { return real.call(this); } };
    HTMLCanvasElement.prototype.getContext = function () { return { ...real.call(this), drawImage() { blits++; } }; };
    reduce = true;
    await mount('<li-textfx text="Nocturne" effect="type"></li-textfx>');
    delete globalThis.OffscreenCanvas;
    expect(blits).toBe(1);
  });

  it('without a 2d context shows plain text (no live class)', async () => {
    HTMLCanvasElement.prototype.getContext = () => null;
    const el = await mount('<li-textfx text="Nocturne"></li-textfx>');
    expect($(el, '.root').classList.contains('live')).toBe(false);
  });

  it('trims the canvas overhang to the room before the viewport edge', async () => {
    const vw = document.documentElement.clientWidth || innerWidth;
    const el = await mount('<li-textfx text="MAKE AN ACCOUNT" effect="type"></li-textfx>');
    el.getBoundingClientRect = () => ({ left: 4, right: vw - 2, top: 0, bottom: 20, width: vw - 6, height: 20 });
    window.dispatchEvent(new Event('resize'));
    const root = $(el, '.root');
    expect(root.style.getPropertyValue('--fx-l')).toBe('4px');
    expect(root.style.getPropertyValue('--fx-r')).toBe('2px');
    expect($(el, '.fx canvas')).toBeTruthy();
  });
});
