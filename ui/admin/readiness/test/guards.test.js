import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-readiness guards', () => {
  it('renders li-* only: no <style>, no style=, no native controls', async () => {
    const { el } = await mount();
    el.shadowRoot.querySelector('li-button[data-act="anyway"]').click();
    await new Promise((r) => setTimeout(r, 0));
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea')).toBeNull();
  });
  it('source has no raw HTML sink, no raw colors, a 30rem layout', () => {
    for (const f of ['Readiness', 'Guard']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/readiness.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/::-webkit-scrollbar-thumb/);
    expect(css).toMatch(/max-width: 30rem/);
  });
});
