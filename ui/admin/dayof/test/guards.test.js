// Kit house rules (notes/ui.md): li-* only in every view, tokens only, themed thin scrollbars,
// 48 px touch targets, and a 360/390 px phone layout that wraps instead of overflowing.
import { readFileSync, readdirSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount, q, tap } from './helpers.js';

afterEach(() => (cleanup(), window.happyDOM.setViewport({ width: 1024 })));
const comps = readdirSync('components').map((f) => `components/${f}`);
const read = (f) => readFileSync(f, 'utf8');
const NATIVE = 'style, [style], select, button, input, textarea, form, [type=number], [type=date], [type=time], [type=file]';

describe('li-admin-dayof guards', () => {
  for (const width of [360, 390]) {
    it(`${width} px: li-* only in every view (manifest, check-out sheet, incident sheet)`, async () => {
      window.happyDOM.setViewport({ width, height: 780 });
      const { el } = await mount({ legs: 5 });
      expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
      await tap(el, '[data-kid=k1] [data-act=checkout]');
      expect(q(el, '[data-sheet] li-button[data-key="0"]')).not.toBeNull();
      expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
      q(el, '[data-sheet]').dispatchEvent(new CustomEvent('close'));
      await tap(el, '[data-act=incident]');
      expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
    });
  }
  it('empty day and helper view hold the rules too', async () => {
    const { el } = await mount({ runs: [] });
    expect(q(el, '[data-empty]').textContent).toBe('No trips for you today.');
    const h = await mount({ role: 'helper' });
    expect(h.el.shadowRoot.querySelector(NATIVE)).toBeNull();
  });
  it('source: no raw HTML sink, no inline style/script, no native inputs', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      expect(read(f), f).not.toMatch(/\{@html|innerHTML|<style|\sstyle=|<select|<input|<button|<form|<textarea|\son[a-z]+="/);
    }
  });
  it('css: tokens only, thin themed scrollbars, 48 px targets, wraps at 360', () => {
    const css = read('components/dayof.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(|:\s*(white|black|red|yellow)\b|(min-)?width:\s*\d{3,}px/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-width: thin/);
    expect(css).toMatch(/li-button::part\(button\) \{ min-block-size: 48px; min-inline-size: 48px; \}/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
    expect(css).toMatch(/minmax\(min\(100%, 9rem\), 1fr\)/);
    expect(css).toMatch(/\.bar, \.sync, \.pm, \.badges \{[^}]*flex-wrap: wrap/);
    expect(css).toMatch(/:host \{[^}]*min-width: 0/);
  });
  it('the pickup code never reaches storage or a log', () => {
    for (const f of [...comps, 'src/api.js', 'src/queue.js']) expect(read(f), f).not.toMatch(/localStorage|sessionStorage|console\.|https?:\/\//);
    expect(read('components/CheckOut.svelte')).not.toMatch(/\bqueue\(|setMeta|\.add\(/);
  });
});
