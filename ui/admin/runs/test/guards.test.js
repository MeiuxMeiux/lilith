import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const NATIVE = 'style, [style], select, button, input, textarea, [type=checkbox], [type=radio], [type=date], [type=time]';

describe('li-admin-runs guards', () => {
  it('renders li-* only in every view: no native controls, no style', async () => {
    const { el } = await mount();
    for (const a of ['edit', 'move', 'bookings']) await act(el, a, '[data-run=r1]');
    expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
    await pick(q(el, 'li-segmented[data-field=view]'), 'templates');
    await act(el, 'edit', '[data-template=t1]');
    expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
  });
  it('source: no raw HTML sink, no raw colors, themed thin scrollbars, wraps narrow', () => {
    for (const f of ['Runs', 'Trips', 'Move', 'Templates', 'Board', 'BoardRow']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/runs.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-width: thin/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
