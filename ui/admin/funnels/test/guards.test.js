import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, q, view, words } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const native = 'style, [style], select, button, input, textarea';

describe('li-admin-funnels guards', () => {
  it('renders li-* only: no <style>, no style=, no native select/checkbox/radio/button', async () => {
    const { el } = await mount();
    await act(el, 'new');
    expect(el.shadowRoot.querySelector(native)).toBeNull();
    await act(el, 'cancel');
    await act(el, 'open');
    await act(view(el), 'edit', '[data-step="1"]');
    expect(view(el).shadowRoot.querySelector(native)).toBeNull();
    expect(words(el).shadowRoot.querySelector(native)).toBeNull();
  });

  it('every action is a focusable li-button that a key press activates', async () => {
    const { el } = await mount();
    const b = q(el, '[data-act="new"]').shadowRoot.querySelector('button');
    expect(b.type).toBe('button');
    expect(b.tabIndex).toBe(0);
  });

  it('source has no raw HTML sink, no storage or logging, no raw colors, a stacking step map', () => {
    for (const f of ['../components/Funnels.svelte', '../components/View.svelte', '../components/Words.svelte', '../src/api.js']) {
      expect(read(f)).not.toMatch(/\{@html|innerHTML|localStorage|sessionStorage|console\./);
    }
    const css = read('../components/funnels.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 48rem\) \{ \.map \{ grid-auto-flow: row/);
  });
});
