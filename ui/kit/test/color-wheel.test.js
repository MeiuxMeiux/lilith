import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/ColorWheel.svelte';
import { CMAX, fromHex, toHex } from '../components/ColorWheel.svelte';
import { $, cleanup, key, mount } from './helpers.js';

afterEach(cleanup);
const wheel = (a = '') => mount(`<li-color-wheel label="Brand" name="brand" ${a}></li-color-wheel>`);
const sliders = (w) => [...w.shadowRoot.querySelectorAll('[role=slider]')];
const now = (el) => Number(el.getAttribute('aria-valuenow'));

describe('li-color-wheel', () => {
  it('toHex/fromHex round-trip and clamp to the sRGB gamut', () => {
    for (const h of ['#7c5cff', '#ff7a3d', '#000000', '#ffffff', '#1f9bb8', '#808080']) {
      const p = fromHex(h);
      expect(toHex(p.l, p.c, p.h)).toBe(h);
    }
    expect(toHex(0, 0, 0)).toBe('#000000');
    expect(toHex(1, CMAX, 120)).toBe('#ffffff');
    expect(toHex(0.6, 5, 30)).toMatch(/^#[0-9a-f]{6}$/);
    for (const bad of ['', '#abc', 'zzzzzz', '#12345g', null]) expect(fromHex(bad)).toBeNull();
  });

  it('SVG ring + area with two labelled ARIA sliders; no native control, no inline style', async () => {
    const w = await wheel('value="#7c5cff"');
    expect(w.shadowRoot.querySelectorAll('.seg')).toHaveLength(24);
    expect(w.shadowRoot.querySelectorAll('.cell')).toHaveLength(64);
    const [hue, area] = sliders(w);
    expect(hue.getAttribute('aria-label')).toBe('Brand hue');
    expect(area.getAttribute('aria-label')).toBe('Brand lightness and chroma');
    expect(hue.getAttribute('aria-valuemax')).toBe('359');
    expect(area.getAttribute('aria-valuetext')).toMatch(/^lightness \d+%, chroma 0\.\d\d$/);
    expect(sliders(w).map((s) => s.getAttribute('tabindex'))).toEqual(['0', '0']);
    expect(w.shadowRoot.getElementById($(w, 'svg').getAttribute('aria-labelledby')).textContent).toBe('Brand');
    expect(w.shadowRoot.querySelector('input, select, style, [style]')).toBeNull();
    expect($(w, 'output').textContent).toBe('#7c5cff');
    expect(w.internals.value).toBe('#7c5cff');
  });

  it('hue thumb: arrows 1 deg, PgUp/PgDn 15, Home/End, emits hex', async () => {
    const w = await wheel('value="#7c5cff"');
    const onChange = vi.fn();
    w.addEventListener('change', onChange);
    const [hue] = sliders(w);
    const h0 = now(hue);
    await key(hue, 'ArrowRight');
    expect(now(hue)).toBe(h0 + 1);
    await key(hue, 'PageDown');
    expect(now(hue)).toBe(h0 - 14);
    await key(hue, 'Home');
    expect(now(hue)).toBe(0);
    await key(hue, 'ArrowLeft');
    expect(now(hue)).toBe(359);
    await key(hue, 'End');
    expect(now(hue)).toBe(359);
    const last = onChange.mock.calls.at(-1)[0].detail;
    expect(last.name).toBe('brand');
    expect(last.value).toMatch(/^#[0-9a-f]{6}$/);
    expect(w.value).toBe(last.value);
    expect(w.internals.value).toBe(last.value);
  });

  it('area thumb: Up/Down lightness, PgUp/PgDn 10%, Left/Right chroma, Home/End', async () => {
    const w = await wheel();
    const [, area] = sliders(w);
    expect(now(area)).toBe(60);
    await key(area, 'ArrowUp');
    expect(now(area)).toBe(61);
    await key(area, 'PageDown');
    expect(now(area)).toBe(51);
    await key(area, 'ArrowLeft');
    expect(area.getAttribute('aria-valuetext')).toBe('lightness 51%, chroma 0.14');
    await key(area, 'End');
    expect(now(area)).toBe(100);
    expect(w.value).toBe('#ffffff');
    await key(area, 'Home');
    expect(w.value).toBe('#000000');
  });

  it('pointer on the ring sets hue; a bad value never reaches the form; disabled ignores keys', async () => {
    const w = await wheel();
    $(w, 'svg').getBoundingClientRect = () => ({ left: 0, top: 0, width: 200, height: 200 });
    $(w, '.ring').dispatchEvent(new MouseEvent('pointerdown', { clientX: 200, clientY: 100, bubbles: true }));
    await key($(w, 'svg'), 'Shift');
    expect(now(sliders(w)[0])).toBe(90);
    const b = await wheel('value="red;}x{"');
    expect($(b, 'output').textContent).toMatch(/^#[0-9a-f]{6}$/);
    const d = await wheel('disabled value="#7c5cff"');
    expect(sliders(d).map((s) => s.getAttribute('tabindex'))).toEqual(['-1', '-1']);
    await key(sliders(d)[0], 'ArrowRight');
    expect(d.value).toBe('#7c5cff');
  });
});
