// H14-04 kit controls: li-toggle, li-segmented, li-card-picker, li-chip-picker.
// ARIA roles/states, keyboard, hidden real form fields, change events (fixture "Nocturne").
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import '../components/controls/Toggle.svelte';
import '../components/controls/Segmented.svelte';
import '../components/controls/CardPicker.svelte';
import '../components/controls/ChipPicker.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const fields = (el) => [...el.querySelectorAll('input[data-li-field]')].map((f) => [f.type, f.name, f.value]);
const OPTS = `[{"value":"day","label":"Day"},{"value":"week","label":"Week"},{"value":"month","label":"Month","disabled":true},{"value":"year","label":"Year"}]`;

describe('li-toggle', () => {
  it('is a native button with aria-pressed; click toggles; hidden field follows', async () => {
    const el = await mount('<li-toggle label="Show archived" name="arch" value="1"></li-toggle>');
    const b = $(el, 'button');
    const onChange = vi.fn();
    el.addEventListener('change', onChange);
    expect([b.localName, b.getAttribute('aria-pressed'), b.textContent]).toEqual(['button', 'false', 'Show archived']);
    expect(fields(el)).toEqual([]);
    b.click();
    await settle();
    expect([b.getAttribute('aria-pressed'), el.pressed, el.hasAttribute('pressed')]).toEqual(['true', true, true]);
    expect(fields(el)).toEqual([['hidden', 'arch', '1']]);
    expect(onChange.mock.calls[0][0].detail).toEqual({ pressed: true, name: 'arch', value: '1' });
  });

  it('disabled ignores clicks', async () => {
    const el = await mount('<li-toggle disabled label="X"></li-toggle>');
    $(el, 'button').click();
    await settle();
    expect($(el, 'button').getAttribute('aria-pressed')).toBe('false');
  });
});

for (const tag of ['li-segmented', 'li-card-picker']) {
  describe(tag, () => {
    const radios = (el) => [...el.shadowRoot.querySelectorAll('[role=radio]')];

    it('radiogroup with one tab stop on the chosen radio', async () => {
      const el = await mount(`<${tag} label="Range" name="range" value="week" options='${OPTS}'></${tag}>`);
      expect($(el, '[role=radiogroup]').getAttribute('aria-label')).toBe('Range');
      expect(radios(el).map((r) => r.getAttribute('aria-checked'))).toEqual(['false', 'true', 'false', 'false']);
      expect(radios(el).map((r) => r.tabIndex)).toEqual([-1, 0, -1, -1]);
      expect(fields(el)).toEqual([['hidden', 'range', 'week']]);
    });

    it('arrows move and select (skipping disabled, wrapping); Home/End', async () => {
      const el = await mount(`<${tag} name="range" value="week" options='${OPTS}'></${tag}>`);
      const onChange = vi.fn();
      el.addEventListener('change', onChange);
      await key(radios(el)[1], 'ArrowRight');
      expect(el.value).toBe('year');
      await key(radios(el)[3], 'ArrowDown');
      expect(el.value).toBe('day');
      await key(radios(el)[0], 'End');
      expect(el.value).toBe('year');
      await key(radios(el)[3], 'Home');
      expect(el.value).toBe('day');
      expect(el.shadowRoot.activeElement).toBe(radios(el)[0]);
      expect(fields(el)).toEqual([['hidden', 'range', 'day']]);
      expect(onChange.mock.calls.map((c) => c[0].detail.value)).toEqual(['year', 'day', 'year', 'day']);
    });

    it('click selects; disabled option and disabled group do not', async () => {
      const el = await mount(`<${tag} value="day" options='${OPTS}'></${tag}>`);
      radios(el)[2].click();
      await settle();
      expect(el.value).toBe('day');
      radios(el)[1].click();
      await settle();
      expect(el.value).toBe('week');
      el.disabled = true;
      await settle();
      radios(el)[0].click();
      await settle();
      expect(el.value).toBe('week');
    });
  });
}

describe('li-card-picker cards', () => {
  it('shows description (aria-describedby) and badge', async () => {
    const opts = '[{"value":"pro","label":"Pro","description":"For teams","badge":"New"}]';
    const el = await mount(`<li-card-picker options='${opts}'></li-card-picker>`);
    const card = $(el, '[role=radio]');
    expect(el.shadowRoot.getElementById(card.getAttribute('aria-describedby')).textContent).toBe('For teams');
    expect($(el, '.badge').textContent).toBe('New');
  });
});

describe('li-chip-picker', () => {
  const chips = (el) => [...el.shadowRoot.querySelectorAll('.chip')];
  const CH = '[{"value":"vip","label":"VIP","badge":"12"},{"value":"press","label":"Press"},{"value":"staff","label":"Staff"}]';

  it('group of aria-pressed chips; multi-select keeps option order; hidden field per value', async () => {
    const el = await mount(`<li-chip-picker label="Lists" name="lists" options='${CH}'></li-chip-picker>`);
    expect($(el, '[role=group]').getAttribute('aria-label')).toBe('Lists');
    chips(el)[2].click();
    await settle();
    chips(el)[0].click();
    await settle();
    expect(el.value).toEqual(['vip', 'staff']);
    expect(chips(el).map((c) => c.getAttribute('aria-pressed'))).toEqual(['true', 'false', 'true']);
    expect(fields(el)).toEqual([['hidden', 'lists', 'vip'], ['hidden', 'lists', 'staff']]);
    chips(el)[0].click();
    await settle();
    expect(fields(el)).toEqual([['hidden', 'lists', 'staff']]);
  });

  it('roving focus with arrows; max caps the selection', async () => {
    const el = await mount(`<li-chip-picker max="1" options='${CH}'></li-chip-picker>`);
    expect(chips(el).map((c) => c.tabIndex)).toEqual([0, -1, -1]);
    await key(chips(el)[0], 'ArrowRight');
    expect(chips(el).map((c) => c.tabIndex)).toEqual([-1, 0, -1]);
    expect(el.shadowRoot.activeElement).toBe(chips(el)[1]);
    chips(el)[1].click();
    await settle();
    chips(el)[2].click();
    await settle();
    expect(el.value).toEqual(['press']);
    expect(chips(el)[2].getAttribute('aria-disabled')).toBe('true');
    expect($(el, '.count').textContent).toBe('1 of 1');
  });
});

describe('controls.css', () => {
  it('tokens only and reduced motion honoured', () => {
    const css = readFileSync('components/controls/controls.css', 'utf8');
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\)/);
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?)\(/i);
  });
});
