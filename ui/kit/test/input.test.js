import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Input.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

afterEach(cleanup);

async function type(el, text) {
  const f = $(el, 'input');
  f.value = text;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  f.dispatchEvent(new Event('change', { bubbles: true }));
  await settle();
}

describe('li-input', () => {
  it('is a labelled textbox', async () => {
    const el = await mount('<li-input label="Email" type="email" name="email"></li-input>');
    const f = $(el, 'input');
    expect(f.getAttribute('type')).toBe('email');
    expect($(el, 'label').getAttribute('for')).toBe(f.id);
    expect($(el, 'label').textContent).toBe('Email');
  });

  it('typing updates value, form value and fires change', async () => {
    const el = await mount('<li-input label="Name" name="n"></li-input>');
    const onChange = vi.fn();
    el.addEventListener('change', onChange);
    await type(el, 'Nocturne');
    expect(el.value).toBe('Nocturne');
    expect(el.internals.value).toBe('Nocturne');
    expect(onChange).toHaveBeenCalled();
    expect(onChange.mock.calls.at(-1)[0].detail).toEqual({ value: 'Nocturne' });
  });

  it('wires hint and error to aria-describedby and aria-invalid', async () => {
    const el = await mount('<li-input label="Code" hint="Six digits"></li-input>');
    const f = $(el, 'input');
    expect(f.getAttribute('aria-describedby')).toBe('hint');
    expect(f.hasAttribute('aria-invalid')).toBe(false);
    el.error = 'Too short';
    await settle();
    expect(f.getAttribute('aria-invalid')).toBe('true');
    expect(f.getAttribute('aria-describedby')).toBe('hint error');
    expect($(el, '[role=alert]').textContent).toBe('Too short');
    expect(el.internals.validity.valid).toBe(false);
  });

  it('falls back to text for unknown types and labels by name without a label', async () => {
    const el = await mount('<li-input type="checkbox" name="q"></li-input>');
    expect($(el, 'input').getAttribute('type')).toBe('text');
    expect($(el, 'input').getAttribute('aria-label')).toBe('q');
  });

  it('focus() lands on the inner input', async () => {
    const el = await mount('<li-input label="X"></li-input>');
    el.focus();
    expect(el.shadowRoot.activeElement).toBe($(el, 'input'));
  });

  it('inner input is inline-size 100%, min 0: it never widens its host (UI-02-F2/F3)', () => {
    const css = readFileSync('components/input.css', 'utf8');
    const rule = css.match(/(?:^|\n)input \{([^}]*)\}/)[1];
    expect(rule).toMatch(/inline-size:\s*100%/);
    expect(rule).toMatch(/min-inline-size:\s*0/);
    expect(rule).toMatch(/box-sizing:\s*border-box/);
  });
});
