import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/ColorPicker.svelte';
import { hex } from '../components/ColorPicker.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
// Test-only skin values on the host (happy-dom does not inherit custom properties).
const skin = 'style="--li-accent: #FF7A3D; --li-ok: #5fd39a; --li-danger: #f67"';
const pick = (a = '') => mount(`<li-color-picker label="Glow" name="glow" swatches="accent ok danger" ${skin} ${a}></li-color-picker>`);
const sws = (c) => [...c.shadowRoot.querySelectorAll('[role=radio]')];
const field = (c) => $(c, 'input');

describe('li-color-picker', () => {
  it('hex() normalizes to #rrggbb and rejects the rest', () => {
    expect(hex('#ABC')).toBe('#aabbcc');
    expect(hex('a1b2c3')).toBe('#a1b2c3');
    expect(hex(' #FF7A3D ')).toBe('#ff7a3d');
    for (const bad of ['', '#12', '#12345', 'zzzzzz', '#1234567', 'x;}', null]) expect(hex(bad)).toBe('');
  });

  it('labelled radiogroup of token swatches + hex field; no native color input', async () => {
    const c = await pick();
    const g = $(c, '[role=radiogroup]');
    expect(c.shadowRoot.getElementById(g.getAttribute('aria-labelledby')).textContent).toBe('Glow');
    expect(sws(c).map((s) => s.getAttribute('aria-label'))).toEqual(['accent', 'ok', 'danger']);
    expect(sws(c).map((s) => s.getAttribute('aria-checked'))).toEqual(['false', 'false', 'false']);
    expect(sws(c).map((s) => s.tabIndex)).toEqual([0, -1, -1]);
    expect(field(c).getAttribute('aria-label')).toBe('Glow hex');
    expect(field(c).type).toBe('text');
    expect(c.shadowRoot.querySelector('input[type=color], style, [style]')).toBeNull();
  });

  it('arrows wrap and pick the resolved token as #rrggbb; Home/End', async () => {
    const c = await pick();
    const onChange = vi.fn();
    c.addEventListener('change', onChange);
    sws(c)[0].focus();
    await key(sws(c)[0], 'ArrowRight');
    expect(c.value).toBe('#5fd39a');
    expect(c.shadowRoot.activeElement).toBe(sws(c)[1]);
    expect(sws(c).map((s) => s.getAttribute('aria-checked'))).toEqual(['false', 'true', 'false']);
    expect(sws(c).map((s) => s.tabIndex)).toEqual([-1, 0, -1]);
    await key(sws(c)[1], 'ArrowDown');
    expect(c.value).toBe('#ff6677');
    await key(sws(c)[2], 'ArrowRight');
    expect(c.value).toBe('#ff7a3d');
    await key(sws(c)[0], 'ArrowLeft');
    expect(c.value).toBe('#ff6677');
    await key(sws(c)[2], 'Home');
    expect(c.value).toBe('#ff7a3d');
    expect(onChange.mock.calls[0][0].detail).toEqual({ value: '#5fd39a', name: 'glow', token: 'ok' });
    expect(c.internals.value).toBe('#ff7a3d');
    expect(field(c).value).toBe('#ff7a3d');
  });

  it('hex field: Enter commits normalized; bad input flags aria-invalid, keeps value', async () => {
    const c = await pick('value="#5fd39a"');
    expect(sws(c)[1].getAttribute('aria-checked')).toBe('true');
    field(c).value = 'ABC';
    field(c).dispatchEvent(new Event('input', { bubbles: true }));
    await key(field(c), 'Enter');
    expect(c.value).toBe('#aabbcc');
    expect(field(c).value).toBe('#aabbcc');
    expect(sws(c).every((s) => s.getAttribute('aria-checked') === 'false')).toBe(true);
    field(c).value = 'nope}';
    field(c).dispatchEvent(new Event('input', { bubbles: true }));
    await key(field(c), 'Enter');
    expect(field(c).getAttribute('aria-invalid')).toBe('true');
    expect(c.value).toBe('#aabbcc');
  });

  it('a bad value attribute never reaches CSS or the form; disabled ignores keys', async () => {
    const c = await pick('value="red;}x{"');
    expect(c.internals.value).toBeNull();
    expect(field(c).value).toBe('');
    const d = await pick('disabled');
    expect(sws(d).map((s) => s.tabIndex)).toEqual([-1, -1, -1]);
    await key(sws(d)[0], 'ArrowRight');
    expect(d.value).toBe('');
  });
});
