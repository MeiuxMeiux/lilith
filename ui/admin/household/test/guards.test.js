import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-household guards', () => {
  it('renders li-* only: no <style>, no style=, no native choice controls or buttons', async () => {
    const { el } = await mount();
    const bad = 'style, [style], select, button, input, textarea, [type=checkbox], [type=radio]';
    expect(el.shadowRoot.querySelector(bad)).toBeNull();
    await act(el, 'medical', '[data-kid="k1"]');
    expect(el.shadowRoot.querySelector(bad)).toBeNull();
  });

  it('source has no raw HTML sink, no raw colors, themed scrollbars, wraps on narrow screens', () => {
    for (const f of ['Household', 'Medical']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/household.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/::-webkit-scrollbar-thumb/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
