// REL2-B flavor gallery modes (happy-dom): signed out = showcase (prev / name / next + one
// pressed chip per skin, no review tools, no textarea), a chip swaps the sheet, sets
// <html data-skin> and keeps ?skin= in the URL; signed in = the review dock as before.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { skinUrl } from '../flavors-show.js';
import { limits } from './limits.js';

const tick = () => new Promise((r) => setTimeout(r, 0));
const GALLERY = '<section class="li-flavors" data-island="flavors"><ul class="li-flavor-strip">' +
  ['vesper', 'paper', 'velvet'].map((id) => `<li class="li-flavor" data-skin="${id}"><h3 class="li-flavor-name">${id[0].toUpperCase() + id.slice(1)}</h3>` +
  `<button type="button" class="li-flavor-try" data-skin="${id}">Try</button></li>`).join('') + '</ul></section>';
let calls;
const serve = (csrf) => {
  calls = [];
  globalThis.fetch = async (u, o = {}) => {
    calls.push([o.method || 'GET', u]);
    if (u === '/skin/feedback') return { ok: true, json: async () => ({ csrf }) };
    const id = new URL(u, 'http://h').searchParams.get('skin');
    return { ok: true, text: async () => `<link rel="stylesheet" href="/skin/${id}.css">` };
  };
  document.head.innerHTML = '<link rel="stylesheet" href="/skin/vesper.css">';
  document.body.innerHTML = GALLERY;
  document.documentElement.dataset.skin = 'vesper';
  return document.querySelector('[data-island]');
};

describe('flavors modes', () => {
  beforeEach(() => { vi.resetModules(); document.adoptedStyleSheets = []; history.replaceState(null, '', '/?a=1'); });

  it('signed out: showcase chips swap the skin and keep ?skin=, no review tools', async () => {
    const { default: flavors } = await import('../flavors.js');
    const root = serve('');
    await flavors(root);
    expect(root.dataset.shown).toBe('showcase');
    expect(root.querySelector('textarea, .li-flavor-dock, .li-flavor-star')).toBeNull();
    const chips = [...root.querySelectorAll('.li-flavor-chip')];
    expect(chips.map((c) => [c.textContent, c.getAttribute('aria-pressed')])).toEqual([['Vesper', 'true'], ['Paper', 'false'], ['Velvet', 'false']]);
    chips[2].click();
    await tick(); await tick();
    expect(document.documentElement.dataset.skin).toBe('velvet');
    expect(document.querySelector('link[rel=stylesheet]').getAttribute('href')).toBe('/skin/velvet.css');
    expect(location.search).toBe('?a=1&skin=velvet');
    expect(root.querySelector('.li-flavor-now').textContent).toBe('Velvet');
    expect(calls.some(([m]) => m !== 'GET')).toBe(false); // nothing stored
    root.querySelector('.li-flavor-chips').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    expect(document.activeElement.textContent).toBe('Vesper'); // wraps
  });

  it('signed in: the review dock as before', async () => {
    const { default: flavors } = await import('../flavors.js');
    const root = serve('tok');
    await flavors(root);
    expect(root.dataset.shown).toBe('review');
    expect(root.querySelector('.li-flavor-dock textarea')).not.toBeNull();
    expect(root.querySelector('.li-flavor-chip')).toBeNull();
  });

  it('keeps other params in the ?skin= URL', () => expect(skinUrl('http://h/p?x=2#t', 'paper')).toBe('/p?x=2&skin=paper#t'));
  it('showcase meets the hard limits', () => limits('flavors-show.js'));
});
