// REL-13c pantheon (happy-dom): stars from data-stars, focus or hover shows sigil, creature and
// line in a polite live region; reduced motion is a static grid; no data = served text only.
import { beforeEach, describe, expect, it } from 'vitest';
import pantheon, { hash, place, stars } from '../pantheon.js';
import { limits } from './limits.js';

let reduce;
const STARS = 'Gate:hound:Checks every door;Guide:owl:Answers in the docs;Drill:mole:Restores last night, every night';
const serve = (attr = ` data-stars="${STARS}"`) => {
  document.body.innerHTML = `<div data-island="pantheon"${attr}><p>The guards.</p></div>`;
  return document.querySelector('[data-island]');
};
beforeEach(() => {
  reduce = false;
  localStorage.clear();
  document.adoptedStyleSheets = [];
  window.matchMedia = () => ({ matches: reduce, addEventListener() {}, removeEventListener() {} });
});

describe('pantheon', () => {
  it('parses name:creature:line, caps at 12, drops empty names', () => {
    expect(stars('A:b:c: d;:x:y;')).toEqual([{ name: 'A', creature: 'b', line: 'c:d' }]);
    expect(stars(Array(20).fill('S:c:l').join(';')).length).toBe(12);
  });

  it('places stars inside the sky, the same way every time', () => {
    for (let i = 0; i < 12; i++) {
      const [x, y] = place(`star${i}`, i, 12);
      expect(x).toBeGreaterThanOrEqual(6);
      expect(x).toBeLessThanOrEqual(94);
      expect(y).toBeGreaterThanOrEqual(18);
      expect(y).toBeLessThanOrEqual(82);
    }
    expect(hash('Gate')).toBe(hash('Gate'));
  });

  it('focus on a star tells its sigil, creature and line', () => {
    const el = serve();
    pantheon(el);
    expect(pantheon(el)).toBeNull();
    const btns = el.querySelectorAll('button.pa-star');
    expect(btns.length).toBe(3);
    expect(btns[1].textContent).toBe('Guide');
    btns[1].dispatchEvent(new Event('focus'));
    const card = el.querySelector('.pa-card');
    expect(card.getAttribute('aria-live')).toBe('polite');
    expect(card.textContent).toContain('owl: Answers in the docs');
    expect(card.querySelector('svg path').getAttribute('d')).toMatch(/^M[\d. L]+Z$/);
    expect(el.textContent).toContain('The guards.');
  });

  it('reduced motion is a static grid with every line', () => {
    reduce = true;
    const el = serve();
    pantheon(el);
    expect(el.querySelector('.pa-sky')).toBeNull();
    expect(el.querySelectorAll('.pa-grid li').length).toBe(3);
    expect(el.textContent).toContain('Restores last night');
    expect(el.classList.contains('pa-tw')).toBe(false);
  });

  it('without data it stays the served text', () => {
    const el = serve('');
    expect(pantheon(el)).toBeNull();
    expect(el.innerHTML).toBe('<p>The guards.</p>');
  });

  it('meets the hard limits', () => limits('pantheon.js'));
});
