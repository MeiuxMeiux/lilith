import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/FocalPoint.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const fp = (a = '') => mount(`<li-focal-point src="/m/a.jpg" ${a}></li-focal-point>`);
const mark = (f) => $(f, '[role=slider]');

describe('li-focal-point', () => {
  it('a focusable labelled 2D slider starting at the centre; preview object-position follows', async () => {
    const f = await fp();
    const m = mark(f);
    expect(m.tabIndex).toBe(0);
    expect(m.getAttribute('aria-label')).toBe('Focal point');
    expect(m.getAttribute('aria-valuetext')).toBe('50% across, 50% down');
    expect($(f, 'img').style.getPropertyValue('object-position')).toBe('50% 50%');
    expect($(f, '.frame').style.getPropertyValue('--li-fx')).toBe('50%');
  });

  it('arrows move x/y by 1% (Shift 10%), clamp to 0..1, Home recentres; emits focal', async () => {
    const f = await fp('x="0.98" y="0.5"');
    const on = vi.fn();
    f.addEventListener('focal', on);
    await key(mark(f), 'ArrowRight');
    await key(mark(f), 'ArrowRight');
    await key(mark(f), 'ArrowRight'); // clamped at 1: no event
    expect(on.mock.calls.map((c) => c[0].detail)).toEqual([{ x: 0.99, y: 0.5 }, { x: 1, y: 0.5 }]);
    mark(f).dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', shiftKey: true, bubbles: true }));
    await settle();
    expect(on.mock.calls.at(-1)[0].detail).toEqual({ x: 1, y: 0.4 });
    expect($(f, 'img').style.getPropertyValue('object-position')).toBe('100% 40%');
    expect(f.getAttribute('y')).toBe('0.4');
    await key(mark(f), 'Home');
    expect(on.mock.calls.at(-1)[0].detail).toEqual({ x: 0.5, y: 0.5 });
    await key(mark(f), 'a');
    expect(on).toHaveBeenCalledTimes(4);
  });

  it('click on the preview sets x,y from the pointer and focuses the marker', async () => {
    const f = await fp();
    const on = vi.fn();
    f.addEventListener('focal', on);
    const frame = $(f, '.frame');
    frame.getBoundingClientRect = () => ({ left: 100, top: 50, width: 200, height: 100 });
    frame.dispatchEvent(new MouseEvent('click', { clientX: 150, clientY: 125, bubbles: true }));
    await settle();
    expect(on.mock.calls[0][0].detail).toEqual({ x: 0.25, y: 0.75 });
    expect(f.shadowRoot.activeElement).toBe(mark(f));
    expect(mark(f).getAttribute('aria-valuetext')).toBe('25% across, 75% down');
  });

  it('disabled: out of tab order, ignores keys', async () => {
    const f = await fp('disabled');
    const on = vi.fn();
    f.addEventListener('focal', on);
    expect(mark(f).tabIndex).toBe(-1);
    expect(mark(f).getAttribute('aria-disabled')).toBe('true');
    await key(mark(f), 'ArrowLeft');
    expect(on).not.toHaveBeenCalled();
  });
});
