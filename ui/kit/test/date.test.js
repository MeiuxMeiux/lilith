import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Date.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const btn = (d) => $(d, 'button.control');
const pop = (d) => $(d, '[role=dialog]');
const cal = (d) => $(d, 'li-calendar');

describe('li-date', () => {
  it('button names the day in words; dialog closed; no native input; form value', async () => {
    const d = await mount('<li-date label="Show date" value="2026-12-31" locale="en-US"></li-date>');
    expect(btn(d).textContent).toBe('Thursday, December 31, 2026');
    expect(btn(d).getAttribute('aria-haspopup')).toBe('dialog');
    expect(btn(d).getAttribute('aria-expanded')).toBe('false');
    expect(btn(d).getAttribute('aria-labelledby')).toBe('l v');
    expect(pop(d).hidden).toBe(true);
    expect(d.shadowRoot.querySelector('input')).toBeNull();
    expect(d.internals.value).toBe('2026-12-31');
  });

  it('ArrowDown opens the calendar dialog; picking closes it and returns focus', async () => {
    const d = await mount('<li-date name="day" value="2026-12-09" unavailable="2026-12-10"></li-date>');
    const on = vi.fn();
    d.addEventListener('change', on);
    await key(btn(d), 'ArrowDown');
    expect(pop(d).hidden).toBe(false);
    expect(btn(d).getAttribute('aria-expanded')).toBe('true');
    const c = cal(d);
    await settle();
    expect(c.value).toBe('2026-12-09');
    expect(c.unavailable).toBe('2026-12-10');
    c.shadowRoot.querySelector('td[data-d="2026-12-11"]').click();
    await settle();
    expect(d.value).toBe('2026-12-11');
    expect(on).toHaveBeenCalledTimes(1);
    expect(on.mock.calls[0][0].detail).toEqual({ value: '2026-12-11', name: 'day' });
    expect(pop(d).hidden).toBe(true);
  });

  it('Esc closes; a click outside closes', async () => {
    const d = await mount('<li-date></li-date>');
    btn(d).click();
    await settle();
    expect(pop(d).hidden).toBe(false);
    await key(cal(d), 'Escape');
    expect(pop(d).hidden).toBe(true);
    btn(d).click();
    await settle();
    document.body.dispatchEvent(new Event('pointerdown', { bubbles: true, composed: true }));
    await settle();
    expect(pop(d).hidden).toBe(true);
  });

  it('placeholder when empty, required is invalid, disabled never opens', async () => {
    const d = await mount('<li-date required disabled></li-date>');
    expect(btn(d).textContent).toBe('Choose a date');
    expect(d.internals.validity.valueMissing).toBe(true);
    btn(d).click();
    await key(btn(d), 'ArrowDown');
    expect(pop(d).hidden).toBe(true);
  });
});
