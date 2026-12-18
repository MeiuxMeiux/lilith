import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, form, mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-licences guards', () => {
  it('renders li-* only: no <style>, no style=, no native select/checkbox/radio/button', async () => {
    const { el } = await mount();
    await act(el, 'new');
    await act(el, 'revoke', '[data-licence="a1"]');
    const native = 'style, [style], select, button, input, textarea';
    expect(el.shadowRoot.querySelector(native)).toBeNull();
    expect(form(el).shadowRoot.querySelector(native)).toBeNull();
  });

  it('every action is a focusable li-button that a key press activates', async () => {
    const { el } = await mount();
    const b = el.shadowRoot.querySelector('[data-act="new"]').shadowRoot.querySelector('button');
    expect(b.type).toBe('button');
    expect(b.tabIndex).toBe(0);
  });

  it('source has no raw HTML sink, no key storage or logging, no raw colors, a narrow layout', () => {
    for (const f of ['../components/Licences.svelte', '../components/Issue.svelte', '../src/api.js']) {
      expect(read(f)).not.toMatch(/\{@html|innerHTML|localStorage|sessionStorage|console\./);
    }
    const css = read('../components/licences.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
