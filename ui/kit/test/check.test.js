import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Check.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const box = (el) => $(el, '[role=checkbox]');

describe('li-check', () => {
  it('has role=checkbox, is focusable and labelled', async () => {
    const el = await mount('<li-check label="Agree"></li-check>');
    expect(box(el).getAttribute('aria-checked')).toBe('false');
    expect(box(el).getAttribute('tabindex')).toBe('0');
    const id = box(el).getAttribute('aria-labelledby');
    expect(el.shadowRoot.getElementById(id).textContent).toBe('Agree');
  });

  it('Space toggles, Enter does not', async () => {
    const el = await mount('<li-check name="tos"></li-check>');
    const onChange = vi.fn();
    el.addEventListener('change', onChange);
    await key(box(el), 'Enter');
    expect(box(el).getAttribute('aria-checked')).toBe('false');
    await key(box(el), ' ');
    expect(box(el).getAttribute('aria-checked')).toBe('true');
    expect(el.checked).toBe(true);
    expect(onChange).toHaveBeenCalledOnce();
  });

  it('indeterminate is aria-checked=mixed and cleared by a toggle', async () => {
    const el = await mount('<li-check indeterminate></li-check>');
    expect(box(el).getAttribute('aria-checked')).toBe('mixed');
    box(el).click();
    await settle();
    expect(box(el).getAttribute('aria-checked')).toBe('true');
    expect(el.indeterminate).toBe(false);
  });

  it('required reports valueMissing until checked; form value follows', async () => {
    const el = await mount('<li-check required value="y"></li-check>');
    expect(box(el).getAttribute('aria-required')).toBe('true');
    expect(el.internals.validity.valid).toBe(false);
    await key(box(el), ' ');
    expect(el.internals.validity.valid).toBe(true);
    expect(el.internals.value).toBe('y');
  });

  it('disabled ignores input and leaves the tab order', async () => {
    const el = await mount('<li-check disabled></li-check>');
    expect(box(el).getAttribute('tabindex')).toBe('-1');
    await key(box(el), ' ');
    expect(box(el).getAttribute('aria-checked')).toBe('false');
  });
});
