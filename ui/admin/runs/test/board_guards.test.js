import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import '../src/board.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, q, wait } from './helpers.js';
import { boardServer } from './board_mock.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const NATIVE = 'style, [style], select, button, input, textarea, [type=checkbox], [type=radio], [type=date], [type=time], [type=file]';
async function mount(tag) {
  const s = boardServer({ stepped: true });
  const el = Object.assign(document.createElement(tag), { run: 'r1', api: s.api, stepUp: async () => true, save: () => {} });
  document.body.append(el);
  await wait();
  return el;
}

describe('board + policy guards', () => {
  it('renders li-* only in every view and sheet: no native controls, no style', async () => {
    const el = await mount('li-runs-board');
    for (const s of ['s1', 's2']) await act(el, 'pay', `[data-seat=${s}]`);
    await act(el, 'override', '[data-seat=s1]');
    expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
    await act(el, 'rain');
    expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
    await act(el, 'rain-cancel');
    await act(el, 'checks');
    expect(q(el, '[data-checks-editor]')).not.toBeNull();
    expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
    const p = await mount('li-runs-policy');
    expect(p.shadowRoot.querySelector(NATIVE)).toBeNull();
  });
  it('source: no raw HTML sink, no raw colors, themed thin scrollbars, wraps narrow', () => {
    for (const f of ['Board', 'BoardRow', 'BoardRain', 'BoardChecks', 'Policy']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML|style=/);
    const css = read('../components/board.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-width: thin/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
