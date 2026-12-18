// H14-03 palette in the shell: Ctrl/Cmd+K, keyword search, server-filtered entries, recents and
// pins at the top, actions, and the combobox/listbox ARIA wiring.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { mount, nav, stored, wait } from './rail-fixture.js';

beforeEach(() => (localStorage.clear(), history.replaceState(null, '', '#')));
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

const pal = (el) => el.shadowRoot.querySelector('li-command-palette');
const field = (el) => pal(el).shadowRoot.querySelector('[role=combobox]');
const options = (el) => [...pal(el).shadowRoot.querySelectorAll('[role=option]')].map((o) => o.firstChild.textContent);
async function open(el, meta = false) {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: !meta, metaKey: meta, bubbles: true }));
  await wait();
}
async function type(el, text) {
  field(el).value = text;
  field(el).dispatchEvent(new Event('input', { bubbles: true }));
  await wait();
}

describe('admin palette', () => {
  it('Cmd+K opens a labelled modal combobox over a listbox', async () => {
    const el = await mount();
    await open(el, true);
    const dlg = pal(el).shadowRoot.querySelector('[role=dialog]');
    expect(dlg.getAttribute('aria-modal')).toBe('true');
    expect(field(el).getAttribute('aria-controls')).toBe('lb');
    expect(field(el).getAttribute('aria-activedescendant')).toBe('o0');
    expect(pal(el).shadowRoot.activeElement).toBe(field(el));
  });

  it('lists what the server sent; a keyword finds its entry; Enter navigates', async () => {
    const el = await mount();
    await open(el);
    expect(options(el)).toContain('Go to Events');
    expect(options(el)).toContain('Go to Guests');
    await type(el, 'gigs');
    expect(options(el)[0]).toBe('Go to Events');
    await key(field(el), 'Enter');
    await wait();
    expect(location.hash).toBe('#/p/events');
    expect(nav(el).querySelector('[aria-current="page"]').dataset.id).toBe('events');
  });

  it('recently visited entries come first with a Recent hint', async () => {
    const el = await mount();
    for (const id of ['m2', 'theme']) {
      nav(el).querySelector(`[data-id="${id}"]`).click();
      await wait();
    }
    await open(el);
    expect(options(el).slice(0, 2)).toEqual(['Go to Theme', 'Go to Media 2']);
    expect(pal(el).querySelector('li-command').getAttribute('hint')).toBe('Recent');
  });

  it('actions: pin the current page, collapse the menu, switch density', async () => {
    const el = await mount();
    for (const q of ['pin overview', 'collapse menu', 'comfortable rows']) {
      await open(el);
      await type(el, q);
      await key(field(el), 'Enter');
      await wait();
    }
    expect(stored()).toMatchObject({ pins: ['home'], collapsed: true, density: 'comfortable' });
    expect(nav(el).querySelectorAll('.railbtn').length).toBe(3);
  });

  it('Esc closes and gives focus back', async () => {
    const el = await mount();
    const btn = el.shadowRoot.querySelector('[data-walkthrough="palette"]');
    btn.focus();
    await open(el);
    await key(field(el), 'Escape');
    expect(pal(el).open).toBe(false);
    expect(el.shadowRoot.activeElement).toBe(btn);
  });
});
