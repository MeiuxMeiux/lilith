import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-community guards', () => {
  it('renders li-* only: no <style>, no style=, no native select/checkbox/radio/button/input', async () => {
    const { el } = await mount({ perms: ['*'] });
    await act(el, 'approve', '[data-item="c1"]');
    await act(el, 'ban', '[data-part="members"]');
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea')).toBeNull();
  });

  it('sources have no raw HTML sink, no raw colors, themed scrollbars, a 360 px layout', () => {
    for (const f of ['Community', 'Item', 'Act', 'Members', 'Rules'].map((n) => `${n}.svelte`)) {
      expect(read(`../components/${f}`)).not.toMatch(/\{@html|innerHTML|<style/);
    }
    const css = read('../components/community.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
