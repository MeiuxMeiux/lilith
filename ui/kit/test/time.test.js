import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Time.svelte';
import { zoneLabel } from '../src/dates.js';
import { $, cleanup, key, mount } from './helpers.js';

afterEach(cleanup);
const spins = (t) => [...t.shadowRoot.querySelectorAll('[role=spinbutton]')];

describe('li-time', () => {
  it('spinbuttons in a labelled group, no native input, form value', async () => {
    const t = await mount('<li-time label="Doors" value="21:05"></li-time>');
    const [h, m] = spins(t);
    expect($(t, '[role=group]').getAttribute('aria-labelledby')).toBe('l');
    expect([h.getAttribute('aria-label'), h.getAttribute('aria-valuenow'), h.textContent]).toEqual(['Hours', '21', '21']);
    expect([m.getAttribute('aria-valuenow'), m.textContent]).toEqual(['5', '05']);
    expect(t.shadowRoot.querySelector('input')).toBeNull();
    expect(t.internals.value).toBe('21:05');
  });

  it('arrows step and wrap, PageUp/Down 6 h / 10 min, Home/End, minutes snap to step', async () => {
    const t = await mount('<li-time name="at" value="23:58" step="15"></li-time>');
    const on = vi.fn();
    t.addEventListener('change', on);
    const [h, m] = spins(t);
    await key(h, 'ArrowUp');
    expect(t.value).toBe('00:58');
    await key(h, 'PageDown');
    expect(t.value).toBe('18:58');
    await key(m, 'ArrowUp');
    expect(t.value).toBe('18:00'); // 58 -> next quarter, wraps the minute only
    await key(m, 'ArrowDown');
    expect(t.value).toBe('18:45');
    await key(m, 'PageUp');
    expect(t.value).toBe('18:55');
    await key(m, 'Home');
    await key(h, 'End');
    expect(t.value).toBe('23:00');
    await key(m, 'End');
    expect(t.value).toBe('23:45');
    expect(on.mock.calls[0][0].detail).toEqual({ value: '00:58', name: 'at', tz: '' });
  });

  it('digits type into a segment; blank shows -- and announces blank', async () => {
    const t = await mount('<li-time></li-time>');
    const [h, m] = spins(t);
    expect(h.textContent).toBe('--');
    expect(h.getAttribute('aria-valuetext')).toBe('blank');
    await key(h, '0');
    await key(h, '9');
    await key(m, '3');
    await key(m, '0');
    expect(t.value).toBe('09:30');
  });

  it('hour12: 1..12 hours and an AM/PM spinbutton; value stays 24 h', async () => {
    const t = await mount('<li-time value="00:30" hour12></li-time>');
    const [h, , p] = spins(t);
    expect([h.textContent, h.getAttribute('aria-valuemin'), h.getAttribute('aria-valuemax')]).toEqual(['12', '1', '12']);
    expect(p.getAttribute('aria-valuetext')).toBe('AM');
    await key(p, 'ArrowUp');
    expect(t.value).toBe('12:30');
    expect(spins(t)[2].textContent).toBe('PM');
    await key(p, 'a');
    expect(t.value).toBe('00:30');
  });

  it('time zone is plain text describing the group', async () => {
    const t = await mount('<li-time value="20:00" tz="America/New_York" locale="en-US"></li-time>');
    const z = $(t, '#z');
    expect(z.textContent).toMatch(/^Eastern (Standard|Daylight) Time$/);
    expect($(t, '[role=group]').getAttribute('aria-describedby')).toBe('z');
    expect(zoneLabel('Nowhere/Land')).toBe('Nowhere/Land');
    expect(zoneLabel('Europe/London', 'en-GB', new Date(Date.UTC(2026, 0, 5)))).toBe('Greenwich Mean Time');
  });

  it('disabled: not focusable, keys ignored; 44 px targets', async () => {
    const t = await mount('<li-time value="10:00" disabled></li-time>');
    await key(spins(t)[0], 'ArrowUp');
    expect(t.value).toBe('10:00');
    expect(spins(t)[0].getAttribute('tabindex')).toBe('-1');
    expect(readFileSync('components/time.css', 'utf8')).toMatch(/\.seg \{[^}]*min-block-size: var\(--li-tap\)/);
  });
});
