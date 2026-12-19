// REL-13a depth hero (happy-dom): five planes mount once behind the served text, art paths are
// same-origin only, gradients stand in for pending art, and the tier follows level + frame time.
// Plus the hard limits for the island's module graph: <= 8 kB gzip, CSP-clean.
import { beforeEach, describe, expect, it } from 'vitest';
import depthHero, { planes, src, tier } from '../depth-hero.js';
const tick = () => new Promise((r) => setTimeout(r, 0));
import { limits } from './limits.js';

let reduce;
beforeEach(() => {
  globalThis.fetch = async () => ({ ok: false }); // REL2-B: islands ask for their manifests
  reduce = false;
  localStorage.clear();
  document.adoptedStyleSheets = [];
  document.body.innerHTML = '<div data-island="depth-hero" data-planes="/art/far.avif //evil.example/x.png /art/../k.png"><p>Hello</p></div>';
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  globalThis.IntersectionObserver = undefined;
});
const host = () => document.querySelector('[data-island]');

describe('depth hero', () => {
  it('mounts five planes once, aria-hidden, keeping the served text', () => {
    depthHero(host());
    expect(depthHero(host())).toBeNull();
    const scene = host().querySelector('.dh-scene');
    expect(scene.getAttribute('aria-hidden')).toBe('true');
    expect(scene.querySelectorAll('.dh-plane').length).toBe(5);
    expect(host().textContent).toContain('Hello');
  });

  it('takes same-origin art only; the rest stay gradients', () => {
    depthHero(host());
    const imgs = [...host().querySelectorAll('img')];
    expect(imgs.map((i) => i.getAttribute('src'))).toEqual(['/art/far.avif']);
    expect(imgs[0].alt).toBe('');
    expect(planes('/a.webp')).toEqual(['/a.webp', null, null, null, null]);
    for (const bad of ['https://x.test/a.png', '//x/a.png', '/a.svg', '/a b.png', '/../a.png', 'a.png']) expect(src(bad)).toBeNull();
  });

  it('tiers: reduced motion is a still frame; a slow device drops full to calm', () => {
    expect(tier('off', 5)).toBe('off');
    expect(tier('full', 16)).toBe('full');
    expect(tier('full', 40)).toBe('calm');
    expect(tier('calm', 40)).toBe('calm');
    reduce = true;
    depthHero(host());
    expect(host().classList.contains('dh-move')).toBe(false);
    expect(host().classList.contains('dh-glint')).toBe(false);
  });

  it('moves at calm: scroll parallax on, no pointer sheen', () => {
    depthHero(host());
    expect(host().classList.contains('dh-move')).toBe(true);
    expect(host().classList.contains('dh-glint')).toBe(false);
  });

  it('REL2-B: no data-planes reads /art/hero.json', async () => {
    const real = globalThis.fetch;
    globalThis.fetch = async (u) => ({ ok: u === '/art/hero.json', json: async () => ({ planes: ['/art/hero-960.webp'] }) });
    try {
      document.body.innerHTML = '<div data-island="depth-hero"><p>Hi</p></div>';
      const el = document.querySelector('[data-island]');
      depthHero(el);
      await tick();
      expect([...el.querySelectorAll('.dh-plane img')].map((i) => i.getAttribute('src'))).toEqual(['/art/hero-960.webp']);
      expect(el.dataset.art).toBe('hero');
    } finally {
      globalThis.fetch = real;
    }
  });

  it('meets the hard limits', () => limits('depth-hero.js'));
});
