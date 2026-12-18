// Micro-interactions + preset tokens (happy-dom): the held frame sheet always applies, the
// motion sheet only while the level is not off; motion is opacity/transform only and timed by
// tokens; the booking island marks step direction and success; reveal reads --li-stagger and
// --li-reveal (fade = no travel, none = all shown); the page transition is capped at 600 ms.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';
import micro, { MOVE, STILL } from '../../kit/motion/micro.js';
import reveal, { CSS as RV } from '../motion-reveal.js';
import { CSS as TR } from '../motion-transition.js';

let reduce;
const css = () => document.adoptedStyleSheets.map((s) => [...s.cssRules].map((r) => r.cssText).join('')).join('');
beforeEach(() => {
  reduce = false;
  localStorage.clear();
  document.adoptedStyleSheets = [];
  document.body.innerHTML = '';
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = class { observe() {} unobserve() {} disconnect() {} };
});

describe('micro sheets', () => {
  it('reduced motion keeps the held frame only', () => {
    reduce = true;
    micro(document.body, 'mixes');
    expect(document.adoptedStyleSheets.length).toBe(1);
  });
  it('full level adds the motion sheet', () => {
    localStorage.setItem('li-motion', 'full');
    micro(document.body, 'booking');
    expect(document.adoptedStyleSheets.length).toBe(2);
  });
  it('animates opacity/transform only, timed by tokens, idle bars only while playing', () => {
    const all = Object.values(MOVE).join('') + Object.values(STILL).join('');
    for (const [, body] of all.matchAll(/@keyframes [\w-]+\{(.*?\})\}/g)) expect(body).not.toMatch(/width|height|margin|top|left/);
    expect(all).not.toMatch(/\d+ms(?!\))/); // raw durations only as token fallbacks
    expect(MOVE.mixes).toMatch(/\[data-state=playing\] \.li-mixbar-eq i\{animation/);
    expect(STILL.mixes).not.toMatch(/animation/);
  });
});

describe('booking hooks', () => {
  it('step changes set data-dir, success sets data-state', () => {
    const src = readFileSync(resolve(process.cwd(), 'booking.js'), 'utf8');
    expect(src).toMatch(/form\.dataset\.dir = .*'back' : 'next'/);
    expect(src).toMatch(/form\.dataset\.state = 'sent'/);
    expect(MOVE.booking).toMatch(/data-dir=back/);
  });
});

describe('preset tokens in reveal + transition', () => {
  const items = (n) => {
    const el = document.createElement('div');
    for (let i = 0; i < n; i++) el.append(document.createElement('p'));
    document.body.append(el);
    for (const p of el.children) p.getBoundingClientRect = () => ({ top: 5000 });
    return el;
  };
  it('stagger and travel come from tokens', () => {
    expect(RV).toMatch(/var\(--li-stagger,70ms\)/);
    expect(RV).toMatch(/var\(--li-rv-d,1\)/);
  });
  it('--li-reveal none shows all, fade drops the travel', () => {
    localStorage.setItem('li-motion', 'full');
    const a = items(2);
    a.style.setProperty('--li-reveal', 'none');
    reveal(a);
    expect([...a.children].every((p) => p.classList.contains('li-in'))).toBe(true);
    const b = items(2);
    b.style.setProperty('--li-reveal', 'fade');
    reveal(b);
    expect(b.style.getPropertyValue('--li-rv-d')).toBe('0');
    expect([...b.children].every((p) => p.classList.contains('li-rv'))).toBe(true);
  });
  it('page transition uses --li-motion-page, capped at 600 ms', () => {
    expect(TR).toMatch(/min\(var\(--li-motion-page,var\(--li-motion-slow,420ms\)\),600ms\)/);
  });
});
