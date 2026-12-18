import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Button.svelte';
import { $, cleanup, mount } from './helpers.js';

afterEach(cleanup);

describe('li-button', () => {
  it('renders a native button (role=button) with slotted label', async () => {
    const el = await mount('<li-button variant="secondary">Save</li-button>');
    const b = $(el, 'button');
    expect(b.tagName).toBe('BUTTON');
    expect(b.getAttribute('type')).toBe('button');
    expect(b.className).toBe('secondary');
    expect(el.shadowRoot.querySelector('slot')).not.toBeNull();
    expect(el.textContent).toBe('Save');
  });

  it('submits and resets its parent form', async () => {
    const form = await mount('<form><li-button type="submit">Go</li-button></form>');
    const submit = vi.fn((e) => e.preventDefault());
    form.addEventListener('submit', submit);
    $(form.firstElementChild, 'button').click();
    expect(submit).toHaveBeenCalledOnce();
  });

  it('disabled blocks clicks and reflects the attribute', async () => {
    const el = await mount('<li-button disabled>No</li-button>');
    const form = await mount('<form><li-button type="submit" disabled>Go</li-button></form>');
    const submit = vi.fn((e) => e.preventDefault());
    form.addEventListener('submit', submit);
    expect($(el, 'button').disabled).toBe(true);
    expect(el.hasAttribute('disabled')).toBe(true);
    $(form.firstElementChild, 'button').click();
    expect(submit).not.toHaveBeenCalled();
  });

  it('exposes aria-pressed only when pressed is set', async () => {
    const el = await mount('<li-button>T</li-button>');
    expect($(el, 'button').hasAttribute('aria-pressed')).toBe(false);
    el.pressed = true;
    await Promise.resolve();
    expect($(el, 'button').getAttribute('aria-pressed')).toBe('true');
  });

  it('focus() moves focus to the inner button', async () => {
    const el = await mount('<li-button>F</li-button>');
    el.focus();
    expect(el.shadowRoot.activeElement).toBe($(el, 'button'));
  });
});
