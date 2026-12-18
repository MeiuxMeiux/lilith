import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Select.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const html = (a = '') => `<li-select label="Plan" name="plan" placeholder="Pick one" ${a}>
  <li-option value="free">Free</li-option>
  <li-option value="pro">Pro</li-option>
  <li-option value="plus" disabled>Plus</li-option>
  <li-option value="team">Team</li-option>
</li-select>`;
const box = (s) => $(s, '[role=combobox]');
const opts = (s) => [...s.shadowRoot.querySelectorAll('[role=option]')];

describe('li-select', () => {
  it('combobox + listbox roles, labelled, no native select', async () => {
    const s = await mount(html());
    const c = box(s);
    expect(c.getAttribute('aria-haspopup')).toBe('listbox');
    expect(c.getAttribute('aria-expanded')).toBe('false');
    expect(s.shadowRoot.getElementById(c.getAttribute('aria-controls')).getAttribute('role')).toBe('listbox');
    expect(s.shadowRoot.getElementById(c.getAttribute('aria-labelledby')).textContent).toBe('Plan');
    expect(s.shadowRoot.querySelector('select')).toBeNull();
    expect(opts(s).map((o) => o.textContent)).toEqual(['Free', 'Pro', 'Plus', 'Team']);
    expect(c.textContent.trim()).toBe('Pick one');
  });

  it('opens on ArrowDown, moves active over disabled, Enter picks and closes', async () => {
    const s = await mount(html());
    const onChange = vi.fn();
    s.addEventListener('change', onChange);
    await key(box(s), 'ArrowDown');
    expect(box(s).getAttribute('aria-expanded')).toBe('true');
    expect(box(s).getAttribute('aria-activedescendant')).toBe('o0');
    await key(box(s), 'ArrowDown');
    await key(box(s), 'ArrowDown');
    expect(box(s).getAttribute('aria-activedescendant')).toBe('o3');
    await key(box(s), 'ArrowDown');
    expect(box(s).getAttribute('aria-activedescendant')).toBe('o3');
    await key(box(s), 'Home');
    expect(box(s).getAttribute('aria-activedescendant')).toBe('o0');
    await key(box(s), 'End');
    await key(box(s), 'Enter');
    expect(s.value).toBe('team');
    expect(box(s).getAttribute('aria-expanded')).toBe('false');
    expect(box(s).hasAttribute('aria-activedescendant')).toBe(false);
    expect(opts(s)[3].getAttribute('aria-selected')).toBe('true');
    expect(onChange.mock.calls[0][0].detail).toEqual({ value: 'team', name: 'plan' });
    expect(s.internals.value).toBe('team');
  });

  it('Esc closes without picking; Space opens on the current value', async () => {
    const s = await mount(html('value="pro"'));
    await key(box(s), ' ');
    expect(box(s).getAttribute('aria-activedescendant')).toBe('o1');
    await key(box(s), 'ArrowDown');
    await key(box(s), 'Escape');
    expect(box(s).getAttribute('aria-expanded')).toBe('false');
    expect(s.value).toBe('pro');
  });

  it('typeahead selects by prefix when closed, moves active when open', async () => {
    const s = await mount(html());
    await key(box(s), 't');
    expect(s.value).toBe('team');
    await new Promise((r) => setTimeout(r, 650));
    await key(box(s), 'ArrowUp');
    await key(box(s), 'f');
    expect(box(s).getAttribute('aria-activedescendant')).toBe('o0');
    await key(box(s), 'Tab');
    expect(s.value).toBe('free');
  });

  it('click opens and picks; disabled options and disabled select ignored', async () => {
    const s = await mount(html('required'));
    expect(s.internals.validity.valid).toBe(false);
    box(s).click();
    await settle();
    opts(s)[2].click();
    await settle();
    expect(s.value).toBe('');
    opts(s)[1].click();
    await settle();
    expect(s.value).toBe('pro');
    expect(s.internals.validity.valid).toBe(true);
    const d = await mount(html('disabled'));
    expect(box(d).getAttribute('tabindex')).toBe('-1');
    await key(box(d), 'ArrowDown');
    expect(box(d).getAttribute('aria-expanded')).toBe('false');
  });
});
