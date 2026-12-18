import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-visits guards', () => {
  it('renders li-* only: no <style>, no style= (bar virtual spacers), no native controls', async () => {
    const { el } = await mount();
    await pick(q(el, 'li-segmented'), 'custom');
    await act(el, 'forget');
    expect(el.shadowRoot.querySelector('style, [style]:not([data-spacer]), select, button, input, textarea')).toBeNull();
  });

  it('source has no raw HTML sink, no raw colors, themed scrollbars, a 30rem layout', () => {
    for (const f of ['Visits', 'Rows', 'Forget']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/visits.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/::-webkit-scrollbar-thumb/);
    expect(css).toMatch(/max-width: 30rem/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
