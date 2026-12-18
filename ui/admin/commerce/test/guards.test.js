import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount, wait } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const TAGS = ['li-commerce-counter', 'li-commerce-catalog', 'li-commerce-fulfilment', 'li-commerce-finance'];

describe('li-commerce-* guards', () => {
  it('render li-* only: no <style>, no style=, no native select/checkbox/radio/button/input', async () => {
    for (const tag of TAGS) {
      const { el } = await mount(tag);
      el.shadowRoot.querySelector('li-button[data-act]:not([data-act="details"])')?.click();
      await wait();
      expect(el.shadowRoot.querySelector('[role=group]'), tag).not.toBeNull();
      expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea'), tag).toBeNull();
      cleanup();
    }
  });

  it('source has no raw HTML sink, no raw colors, themed scrollbars, a 360 px layout', () => {
    for (const f of ['Counter', 'Catalog', 'Fulfilment', 'Finance', 'OrderCard', 'Confirm']) {
      expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML|style=/);
    }
    const css = read('../components/commerce.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
