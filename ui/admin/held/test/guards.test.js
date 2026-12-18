import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-held guards', () => {
  it('renders li-* only: no <style>, no style=, no native select/checkbox/radio/button', async () => {
    const { el } = await mount();
    await act(el, '01A', 'release');
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea')).toBeNull();
  });

  it('source has no raw HTML sink, no raw colors, themed scrollbars, a 360 px layout', () => {
    const svelte = read('../components/Held.svelte');
    expect(svelte).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/held.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
