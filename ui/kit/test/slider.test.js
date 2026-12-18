import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Slider.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const thumb = (s) => $(s, '[role=slider]');
const now = (s) => thumb(s).getAttribute('aria-valuenow');

describe('li-slider', () => {
  it('role=slider with range, value, label; position via CSSOM custom prop', async () => {
    const s = await mount('<li-slider label="Volume" value="40" min="0" max="200" step="10"></li-slider>');
    const t = thumb(s);
    expect(t.getAttribute('tabindex')).toBe('0');
    expect(t.getAttribute('aria-valuemin')).toBe('0');
    expect(t.getAttribute('aria-valuemax')).toBe('200');
    expect(now(s)).toBe('40');
    expect(t.getAttribute('aria-orientation')).toBe('horizontal');
    expect(s.shadowRoot.getElementById(t.getAttribute('aria-labelledby')).textContent).toBe('Volume');
    expect($(s, '.track').style.getPropertyValue('--li-pct')).toBe('20%');
    expect(s.shadowRoot.querySelector('input')).toBeNull();
    expect(s.internals.value).toBe('40');
  });

  it('arrows step, PageUp/PageDown move a tenth, Home/End jump, clamped', async () => {
    const s = await mount('<li-slider name="vol" value="50" step="5"></li-slider>');
    const onChange = vi.fn();
    s.addEventListener('change', onChange);
    await key(thumb(s), 'ArrowRight');
    expect(now(s)).toBe('55');
    await key(thumb(s), 'ArrowUp');
    expect(now(s)).toBe('60');
    await key(thumb(s), 'ArrowLeft');
    await key(thumb(s), 'ArrowDown');
    expect(now(s)).toBe('50');
    await key(thumb(s), 'PageUp');
    expect(now(s)).toBe('60');
    await key(thumb(s), 'PageDown');
    expect(now(s)).toBe('50');
    await key(thumb(s), 'End');
    expect(now(s)).toBe('100');
    await key(thumb(s), 'ArrowRight');
    expect(now(s)).toBe('100');
    await key(thumb(s), 'Home');
    expect(now(s)).toBe('0');
    expect(s.value).toBe(0);
    expect(s.internals.value).toBe('0');
    expect(onChange.mock.calls[0][0].detail).toEqual({ value: 55, name: 'vol' });
    expect(onChange).toHaveBeenCalledTimes(8);
  });

  it('valuetext and disabled', async () => {
    const s = await mount('<li-slider value="3" max="5" valuetext="3 of 5 stars" disabled></li-slider>');
    expect(thumb(s).getAttribute('aria-valuetext')).toBe('3 of 5 stars');
    expect(thumb(s).getAttribute('tabindex')).toBe('-1');
    expect(thumb(s).getAttribute('aria-disabled')).toBe('true');
    await key(thumb(s), 'ArrowRight');
    expect(now(s)).toBe('3');
  });

  it('string props (a Svelte static attribute) are coerced with Number(): no string math (UI-02-F7)', async () => {
    const s = await mount('<li-slider></li-slider>');
    Object.assign(s, { min: '0', max: '2', step: '0.125', value: '0.75' });
    await settle();
    expect(now(s)).toBe('0.75');
    expect(thumb(s).getAttribute('aria-valuemax')).toBe('2');
    expect($(s, '.track').style.getPropertyValue('--li-pct')).toBe('37.5%');
    await key(thumb(s), 'ArrowRight');
    expect(now(s)).toBe('0.875');
    expect(s.value).toBe(0.875);
  });

  it('NaN or empty min/max/step/value fall back to the defaults', async () => {
    const s = await mount('<li-slider></li-slider>');
    Object.assign(s, { min: 'abc', max: '', step: 'nope', value: '?' });
    await settle();
    expect(thumb(s).getAttribute('aria-valuemin')).toBe('0');
    expect(thumb(s).getAttribute('aria-valuemax')).toBe('100');
    expect(now(s)).toBe('0');
    await key(thumb(s), 'ArrowRight');
    expect(now(s)).toBe('1');
  });
});
