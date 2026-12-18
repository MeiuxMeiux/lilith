import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-waivers guards', () => {
  it('renders li-* only: no <style>, no style=, no native choice controls or buttons', async () => {
    const { el } = await mount();
    await act(el, 'diff', '[data-version="2"]');
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, [type=checkbox], [type=radio]')).toBeNull();
    await pick(q(el, 'li-segmented[data-field="view"]'), 'signed');
    expect(el.shadowRoot.querySelector('style, [style], select, button, input')).toBeNull();
  });

  it('source has no raw HTML sink, no raw colors, themed scrollbars, wraps on narrow screens', () => {
    for (const f of ['Waivers', 'Versions', 'Signed', 'Revoke']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/waivers.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/::-webkit-scrollbar-thumb/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
