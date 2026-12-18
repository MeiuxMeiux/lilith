// DS-92 owner motion default: <html data-li-motion-default> (admin setting) beats the skin
// token; a visitor choice and prefers-reduced-motion still win; unknown values are ignored.
import { afterEach, beforeEach, expect, it } from 'vitest';
import level from '../motion-level.js';
import { siteLevel } from '../../kit/motion/level.js';

let reduce;
const html = document.documentElement;
beforeEach(() => {
  localStorage.clear();
  reduce = false;
  window.matchMedia = (q) => ({ matches: q.includes('reduce') ? reduce : false,
    addEventListener() {}, removeEventListener() {} });
});
afterEach(() => html.removeAttribute('data-li-motion-default'));

it('owner default beats the skin; visitor and reduced motion still win', () => {
  document.body.innerHTML = '<div data-li-motion="lively"><div id="l"></div></div>';
  const el = document.body.firstElementChild;
  html.setAttribute('data-li-motion-default', 'off');
  level(el.querySelector('#l'));
  const pressed = () => el.querySelector('[aria-pressed="true"]').dataset.level;
  expect(pressed()).toBe('off');
  el.querySelector('[data-level="full"]').click();
  expect(pressed()).toBe('full');
  localStorage.clear();
  html.setAttribute('data-li-motion-default', 'calm');
  expect(siteLevel(el)).toBe('calm');
  reduce = true;
  expect(siteLevel(el)).toBe('off');
});

it('an unknown or missing owner value falls back to the skin token', () => {
  document.body.innerHTML = '<div data-li-motion="lively"></div>';
  const el = document.body.firstElementChild;
  html.setAttribute('data-li-motion-default', 'bogus');
  expect(siteLevel(el)).toBe('full');
  html.removeAttribute('data-li-motion-default');
  expect(siteLevel(el)).toBe('full');
});
