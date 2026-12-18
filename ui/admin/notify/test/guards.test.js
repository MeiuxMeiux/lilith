import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-notify guards', () => {
  it('renders li-* only: no <style>, no style=, no native controls', async () => {
    const { el } = await mount();
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea')).toBeNull();
  });
  it('source has no raw HTML sink, no raw colors, a 30rem layout', () => {
    expect(read('../components/Notify.svelte')).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/notify.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
  });
});
