// Quote island (happy-dom): price math in integer cents (half-even gratuity), clamp, keyboard,
// buttons, pointer drag, live region and ARIA; served markup has no native controls.
import { beforeEach, describe, expect, it } from 'vitest';
import quote, { bpsOf, clamp, keyHours, label, money, price } from '../quote.js';

const card = (min = 4, max = 12) => {
  document.body.innerHTML = `<section class="li-quote" data-island="quote" data-rate="15000" data-min="${min}" data-max="${max}" data-bps="2000"><p class="li-quote-line" data-quote-line>x</p></section>`;
  const root = document.querySelector('.li-quote');
  return { root, api: quote(root), thumb: () => root.querySelector('[role=slider]'), line: () => root.querySelector('[data-quote-line]').textContent };
};
const key = (el, k) => el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));

describe('math', () => {
  it('prices whole hours in cents', () => {
    expect(price(15000, 4, 2000)).toEqual({ sub: 60000, tip: 12000, total: 72000 });
    expect(price(15000, 5, 2000)).toEqual({ sub: 75000, tip: 15000, total: 90000 });
  });
  it('rounds gratuity half to even', () => {
    expect([bpsOf(5, 5000), bpsOf(15, 5000), bpsOf(7, 5000), bpsOf(1, 4999), bpsOf(1, 5001)]).toEqual([2, 8, 4, 0, 1]);
  });
  it('formats money and the line', () => {
    expect([money(15000), money(15050), money(123456700), money(5)]).toEqual(['$150', '$150.50', '$1,234,567', '$0.05']);
    expect(label(15000, 4, 2000)).toBe('4 hours: $600 + $120 gratuity = $720');
    expect(label(15000, 5, 2000)).toBe('5 hours: $750 + $150 gratuity = $900');
    expect(label(15000, 1, 0)).toBe('1 hour: $150 + $0 gratuity = $150');
  });
  it('clamps and rounds hours', () => {
    expect([clamp(2, 4, 12), clamp(99, 4, 12), clamp(6.4, 4, 12), clamp('x', 4, 12)]).toEqual([4, 12, 6, 4]);
  });
});

describe('keys', () => {
  it('maps keys to hours, clamped', () => {
    expect([keyHours('ArrowRight', 4, 4, 12), keyHours('ArrowLeft', 4, 4, 12), keyHours('PageUp', 10, 4, 12), keyHours('PageDown', 6, 4, 12), keyHours('Home', 9, 4, 12), keyHours('End', 9, 4, 12), keyHours('a', 9, 4, 12)]).toEqual([5, 4, 12, 4, 4, 12, null]);
  });
});

describe('island', () => {
  beforeEach(() => { document.body.innerHTML = ''; });
  it('builds an accessible slider starting at the minimum', () => {
    const { thumb, line, root } = card();
    const t = thumb();
    expect(t.getAttribute('aria-valuemin')).toBe('4');
    expect(t.getAttribute('aria-valuemax')).toBe('12');
    expect(t.getAttribute('aria-valuenow')).toBe('4');
    expect(t.getAttribute('aria-valuetext')).toBe('4 hours: $600 + $120 gratuity = $720');
    expect(t.tabIndex).toBe(0);
    expect(line()).toBe('4 hours: $600 + $120 gratuity = $720');
    expect(root.querySelector('[data-quote-line]').getAttribute('aria-live')).toBe('polite');
    expect(root.querySelector('input,select')).toBeNull();
  });
  it('keyboard moves, clamps, and updates the total', () => {
    const { thumb, line } = card();
    key(thumb(), 'ArrowRight');
    expect(line()).toBe('5 hours: $750 + $150 gratuity = $900');
    key(thumb(), 'ArrowLeft'); key(thumb(), 'ArrowLeft');
    expect(thumb().getAttribute('aria-valuenow')).toBe('4');
    key(thumb(), 'End');
    expect(thumb().getAttribute('aria-valuenow')).toBe('12');
    key(thumb(), 'PageDown');
    expect(thumb().getAttribute('aria-valuenow')).toBe('8');
    key(thumb(), 'Home');
    expect(thumb().getAttribute('aria-valuenow')).toBe('4');
  });
  it('minus and plus buttons step and disable at the ends', () => {
    const { root, thumb } = card(4, 5);
    const [minus, plus] = root.querySelectorAll('.li-quote-step');
    expect(minus.disabled).toBe(true);
    plus.click();
    expect(thumb().getAttribute('aria-valuenow')).toBe('5');
    expect(plus.disabled).toBe(true);
    minus.click();
    expect(thumb().getAttribute('aria-valuenow')).toBe('4');
  });
  it('pointer on the track picks the nearest hour', () => {
    const { root, thumb } = card(4, 12);
    const track = root.querySelector('.li-quote-track');
    track.getBoundingClientRect = () => ({ left: 0, width: 800 });
    track.dispatchEvent(Object.assign(new Event('pointerdown', { bubbles: true }), { clientX: 400, pointerId: 1 }));
    expect(thumb().getAttribute('aria-valuenow')).toBe('8');
    track.dispatchEvent(Object.assign(new Event('pointermove', { bubbles: true }), { clientX: 5000 }));
    expect(thumb().getAttribute('aria-valuenow')).toBe('12');
    track.dispatchEvent(new Event('pointerup', { bubbles: true }));
    track.dispatchEvent(Object.assign(new Event('pointermove', { bubbles: true }), { clientX: 0 }));
    expect(thumb().getAttribute('aria-valuenow')).toBe('12');
  });
  it('mounts once and ignores bad data', () => {
    const { root, api } = card();
    expect(api).not.toBeNull();
    expect(quote(root)).toBeNull();
    document.body.innerHTML = '<section class="li-quote" data-rate="x" data-min="1" data-max="2" data-bps="0"><p data-quote-line></p></section>';
    expect(quote(document.querySelector('.li-quote'))).toBeNull();
  });
});
