// Skin motion preset (happy-dom): chains parse against the textfx registry only (unknown,
// repeated or over-long = none); the hero h1 takes the heading chain, other h1s the
// subheading chain, never h2; a block's own <li-textfx> is left alone; level off / reduced
// motion = plain heading (held final frame) and textfx is never loaded; a changed preset
// re-motions the same markup; the island is lazy (textfx only through a dynamic import).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';
import motionPreset, { EFFECTS, parse, preset, wrap } from '../motion-preset.js';
import { names } from '../../kit/textfx/registry.js';
import '../../kit/textfx/effects.js';

let reduce;
const PAGE = '<section class="li-hero"><h1>Hero</h1></section><main><h1>Title</h1>' +
  '<h2>Section</h2><li-textfx effect="glitch"><h1>Own</h1></li-textfx></main>';
const set = (h, s) => {
  document.documentElement.style.setProperty('--li-fx-heading', h);
  document.documentElement.style.setProperty('--li-fx-subheading', s);
};
beforeEach(() => {
  document.body.innerHTML = PAGE;
  reduce = false;
  localStorage.clear();
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
  set('', '');
});

describe('parse', () => {
  it('mirrors the li-textfx registry exactly', () => {
    expect([...EFFECTS].sort()).toEqual(names().sort());
  });
  it('accepts known chains of up to 3, quoted as served', () => {
    expect(parse('"wipe+dust"')).toBe('wipe+dust');
    expect(parse(" 'Scramble' ")).toBe('scramble');
    expect(parse('"type+wipe+dust"')).toBe('type+wipe+dust');
  });
  it('refuses unknown names, over-long and repeated chains', () => {
    for (const bad of ['"name"', '"wipe+name"', '"type+wipe+glitch+dust"', '"wipe+wipe"', '"wipe+"', '""', '']) {
      expect(parse(bad), bad).toBe('');
    }
  });
});

describe('wrap', () => {
  it('hero h1 gets heading, page title subheading, h2 and own effects untouched', () => {
    set('"wipe+dust"', '"wipe"');
    const made = wrap(document, preset());
    expect(made.map((f) => [f.getAttribute('effect'), f.textContent])).toEqual([['wipe+dust', 'Hero'], ['wipe', 'Title']]);
    expect(document.querySelector('li-textfx[effect=glitch] h1').textContent).toBe('Own');
    expect(document.querySelector('h2').closest('li-textfx')).toBeNull();
    expect(document.querySelector('.li-hero > li-textfx > h1').textContent).toBe('Hero');
  });
  it('no preset = no change', () => {
    expect(wrap(document, preset())).toEqual([]);
    expect(document.body.innerHTML).toBe(PAGE);
  });
  it('a preset change re-motions the same markup with no code change', () => {
    set('"cascade"', '"cascade"');
    expect(wrap(document, preset()).map((f) => f.getAttribute('effect'))).toEqual(['cascade', 'cascade']);
    document.body.innerHTML = PAGE;
    set('"dissolve"', '');
    expect(wrap(document, preset()).map((f) => f.getAttribute('effect'))).toEqual(['dissolve']);
  });
});

describe('island', () => {
  it('reduced motion holds the plain heading and loads nothing', async () => {
    set('"wipe"', '"wipe"');
    reduce = true;
    expect(await motionPreset(document.body)).toEqual([]);
    expect(document.body.innerHTML).toBe(PAGE);
  });
  it('visitor level off holds the plain heading too', async () => {
    set('"wipe"', '"wipe"');
    localStorage.setItem('li-motion', 'off');
    expect(await motionPreset(document.body)).toEqual([]);
  });
  it('is lazy: textfx only through a dynamic import, the loader imports it only on a chain', () => {
    const read = (f) => readFileSync(resolve(process.cwd(), f), 'utf8');
    const src = read('motion-preset.js');
    expect(src).not.toMatch(/^import .*textfx/m);
    expect(src).toMatch(/import\('\.\/textfx\.js'\)/);
    expect(read('islands.js')).toMatch(/--li-fx-heading[\s\S]*import\(`[^`]*motion-preset\.js`\)/);
  });
});
