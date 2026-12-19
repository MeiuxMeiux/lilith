// REL-13b faces fan (happy-dom): panes from data-faces (labels, same-origin shots), the five
// defaults without it, the fan amount follows scroll, reduced motion is the flat row at once.
import { beforeEach, describe, expect, it } from 'vitest';
import facesFan, { faces, fanned, shotsFor } from '../faces-fan.js';
const tick = () => new Promise((r) => setTimeout(r, 0));
import { limits } from './limits.js';

let reduce;
const serve = (attr = '') => {
  document.body.innerHTML = `<div data-island="faces-fan"${attr}><p>Five faces.</p></div>`;
  return document.querySelector('[data-island]');
};
beforeEach(() => {
  globalThis.fetch = async () => ({ ok: false }); // REL2-B: islands ask for their manifests
  reduce = false;
  localStorage.clear();
  document.adoptedStyleSheets = [];
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = undefined;
});
const t = (el) => el.querySelector('.ff-fan').style.getPropertyValue('--ff-t');

describe('faces fan', () => {
  it('mounts the five default panes once, after the served text', () => {
    const el = serve();
    facesFan(el);
    expect(facesFan(el)).toBeNull();
    const caps = [...el.querySelectorAll('figcaption')].map((c) => c.textContent);
    expect(caps).toEqual(['Site', 'Portal', 'Admin', 'Desktop', 'Installer']);
    expect(el.firstElementChild.textContent).toBe('Five faces.');
    expect(el.querySelectorAll('img').length).toBe(0); // gradients until the shots exist
  });

  it('reads labels and same-origin shots only', () => {
    const el = serve(' data-faces="Site=/shots/site.avif|Admin=https://x.test/a.png|Desk"');
    facesFan(el);
    const imgs = [...el.querySelectorAll('img')];
    expect(imgs.map((i) => i.getAttribute('src'))).toEqual(['/shots/site.avif']);
    expect(imgs[0].alt).toBe('Site screenshot');
    expect(faces('A|B|C|D|E|F|G|H|I').length).toBe(7);
  });

  it('fans while below the fold and flattens as the section rises', () => {
    expect(fanned(900, 1000)).toBe(1);
    expect(fanned(500, 1000)).toBe(0.5);
    expect(fanned(100, 1000)).toBe(0);
  });

  it('calm flattens once on view; reduced motion is flat and still', () => {
    const el = serve();
    facesFan(el);
    expect(Number(t(el))).toBe(0);
    reduce = true;
    const still = serve();
    facesFan(still);
    expect(Number(t(still))).toBe(0);
    expect(still.classList.contains('ff-still')).toBe(true);
  });

  it('REL2-B: no data-faces reads /shots/faces.json and follows <html data-skin>', async () => {
    const m = { skins: { vesper: { Site: '/shots/site-vesper.webp', Admin: 'https://x.example/a.webp' }, paper: { Site: '/shots/site-paper.webp' } } };
    const real = globalThis.fetch;
    globalThis.fetch = async (u) => ({ ok: u === '/shots/faces.json', json: async () => m });
    document.documentElement.dataset.skin = 'vesper';
    try {
      const el = serve();
      facesFan(el);
      await tick();
      const srcs = () => [...el.querySelectorAll('img')].map((i) => [i.getAttribute('src'), i.alt]);
      expect(srcs()).toEqual([['/shots/site-vesper.webp', 'Site screenshot']]); // other origin dropped
      expect(el.dataset.shots).toBe('vesper');
      document.documentElement.dataset.skin = 'paper';
      await tick();
      expect(srcs()).toEqual([['/shots/site-paper.webp', 'Site screenshot']]);
      expect(el.dataset.shots).toBe('paper');
      expect(shotsFor(m, 'nope')).toEqual({ Site: '/shots/site-vesper.webp' }); // first skin
      expect(shotsFor(null, 'x')).toEqual({});
    } finally {
      globalThis.fetch = real;
      delete document.documentElement.dataset.skin;
    }
  });

  it('meets the hard limits', () => limits('faces-fan.js'));
});
