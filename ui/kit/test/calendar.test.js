import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Calendar.svelte';
import { readFileSync } from 'node:fs';
import { addMonths, monthGrid, parse } from '../src/dates.js';
import { $, cleanup, mount } from './helpers.js';

afterEach(cleanup);
const at = (c) => c.shadowRoot.querySelector('td[tabindex="0"]').dataset.d;
const cell = (c, d) => c.shadowRoot.querySelector(`td[data-d="${d}"]`);
const press = async (c, key, o = {}) => {
  c.shadowRoot.querySelector('td[tabindex="0"]').dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, composed: true, cancelable: true, ...o }));
  for (let i = 0; i < 4; i++) await Promise.resolve();
  await new Promise((r) => setTimeout(r));
};

describe('dates', () => {
  it('rejects impossible days, clamps month ends, pads grids to weeks', () => {
    expect(parse('2026-02-30')).toBeNull();
    expect(addMonths('2026-01-31', 1)).toBe('2026-02-28');
    const g = monthGrid('2026-12-05');
    expect(g.every((w) => w.length === 7)).toBe(true);
    expect(g[0].indexOf('2026-12-01')).toBe(2); // Tuesday
    expect(monthGrid('2026-12-05', 1)[0].indexOf('2026-12-01')).toBe(1);
  });
});

describe('li-calendar', () => {
  const html = (a = '') => `<li-calendar label="Pick a day" value="2026-12-09" ${a}></li-calendar>`;

  it('ARIA grid: one roving tab stop on the value, labelled, live region, no native input', async () => {
    const c = await mount(html());
    expect($(c, 'table').getAttribute('role')).toBe('grid');
    expect($(c, 'table').getAttribute('aria-labelledby')).toBe('l t');
    expect($(c, '#t').textContent).toMatch(/December 2026/);
    expect(c.shadowRoot.querySelectorAll('td[tabindex="0"]').length).toBe(1);
    expect(at(c)).toBe('2026-12-09');
    expect(cell(c, '2026-12-09').getAttribute('aria-selected')).toBe('true');
    expect(cell(c, '2026-12-09').getAttribute('aria-label')).toMatch(/December 9, 2026/);
    expect($(c, '[role=status]').getAttribute('aria-live')).toBe('polite');
    expect(c.shadowRoot.querySelector('input')).toBeNull();
    expect(c.internals.value).toBe('2026-12-09');
  });

  it('arrows move a day / a week; Home/End the week ends', async () => {
    const c = await mount(html());
    await press(c, 'ArrowRight');
    expect(at(c)).toBe('2026-12-10');
    await press(c, 'ArrowDown');
    expect(at(c)).toBe('2026-12-17');
    await press(c, 'ArrowLeft');
    await press(c, 'ArrowUp');
    expect(at(c)).toBe('2026-12-09');
    await press(c, 'Home');
    expect(at(c)).toBe('2026-12-06'); // Sunday
    await press(c, 'End');
    expect(at(c)).toBe('2026-12-12');
  });

  it('PageUp/PageDown change month (Shift: year), announced in the live region', async () => {
    const c = await mount(html());
    await press(c, 'PageDown');
    expect(at(c)).toBe('2027-01-09');
    expect($(c, '#t').textContent).toMatch(/January 2027/);
    expect($(c, '[role=status]').textContent).toMatch(/January 2027/);
    await press(c, 'PageUp');
    await press(c, 'PageUp', { shiftKey: true });
    expect(at(c)).toBe('2025-12-09');
  });

  it('unavailable days: skipped by focus, not focusable, still announced; busy is pickable', async () => {
    const c = await mount(html('unavailable="2026-12-10, 2026-12-11" busy="2026-12-12"'));
    const d = cell(c, '2026-12-10');
    expect(d.hasAttribute('tabindex')).toBe(false);
    expect(d.getAttribute('aria-disabled')).toBe('true');
    expect(d.getAttribute('aria-label')).toMatch(/December 10, 2026, unavailable/);
    await press(c, 'ArrowRight');
    expect(at(c)).toBe('2026-12-12');
    expect(cell(c, '2026-12-12').getAttribute('aria-label')).toMatch(/busy$/);
    const on = vi.fn();
    c.addEventListener('change', on);
    d.click();
    expect(on).not.toHaveBeenCalled();
    await press(c, 'Enter');
    expect(on.mock.calls[0][0].detail).toEqual({ value: '2026-12-12', name: '' });
    expect(c.value).toBe('2026-12-12');
  });

  it('min/max bound focus and picking', async () => {
    const c = await mount(html('min="2026-12-08" max="2026-12-10"'));
    await press(c, 'ArrowDown');
    expect(at(c)).toBe('2026-12-09');
    await press(c, 'ArrowLeft');
    await press(c, 'ArrowLeft');
    expect(at(c)).toBe('2026-12-08');
    expect(cell(c, '2026-12-07').getAttribute('aria-disabled')).toBe('true');
  });

  it('44 px targets via token', () => {
    const css = readFileSync('components/calendar.css', 'utf8');
    expect(css).toMatch(/--li-tap: var\(--li-target, 2\.75rem\)/);
    expect(css).toMatch(/\.day \{[^}]*block-size: var\(--li-tap\)/);
    expect(css).toMatch(/\.nav \{[^}]*min-block-size: var\(--li-tap\)/);
  });
});
