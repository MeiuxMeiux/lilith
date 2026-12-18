import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Switch.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const sw = (el) => $(el, '[role=switch]');

describe('li-switch', () => {
  it('has role=switch, is focusable and labelled', async () => {
    const el = await mount('<li-switch label="Dark mode"></li-switch>');
    expect(sw(el).getAttribute('aria-checked')).toBe('false');
    expect(sw(el).getAttribute('tabindex')).toBe('0');
    const id = sw(el).getAttribute('aria-labelledby');
    expect(el.shadowRoot.getElementById(id).textContent).toBe('Dark mode');
  });

  it('Space and Enter toggle, other keys do not', async () => {
    const el = await mount('<li-switch name="dm"></li-switch>');
    const onChange = vi.fn();
    el.addEventListener('change', onChange);
    await key(sw(el), ' ');
    expect(sw(el).getAttribute('aria-checked')).toBe('true');
    expect(el.checked).toBe(true);
    expect(el.hasAttribute('checked')).toBe(true);
    await key(sw(el), 'Enter');
    expect(sw(el).getAttribute('aria-checked')).toBe('false');
    await key(sw(el), 'a');
    expect(sw(el).getAttribute('aria-checked')).toBe('false');
    expect(onChange).toHaveBeenCalledTimes(2);
    expect(onChange.mock.calls[0][0].detail).toEqual({ checked: true, name: 'dm' });
  });

  it('click on the label toggles; form value follows', async () => {
    const el = await mount('<li-switch label="On" value="yes"></li-switch>');
    expect(el.internals.value).toBe(null);
    $(el, '.label').click();
    await settle();
    expect(el.internals.value).toBe('yes');
  });

  it('disabled: not focusable, ignores keys and clicks', async () => {
    const el = await mount('<li-switch disabled></li-switch>');
    expect(sw(el).getAttribute('tabindex')).toBe('-1');
    expect(sw(el).getAttribute('aria-disabled')).toBe('true');
    await key(sw(el), ' ');
    sw(el).click();
    await settle();
    expect(sw(el).getAttribute('aria-checked')).toBe('false');
  });
});
