import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { fire, mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const BAD = 'style, [style], select, button, input, textarea';

describe('li-admin-reports guards', () => {
  it('renders li-* only: no <style>, no style=, no native controls', async () => {
    const { el } = await mount();
    for (const v of ['money', 'certs', 'audit']) {
      await fire(el.shadowRoot.querySelector('[data-field="view"]'), { value: v });
      expect(el.shadowRoot.querySelector(BAD)).toBeNull();
    }
  });
  it('never asks for or names a sealed field', () => {
    const src = ['../components/Reports.svelte', '../src/api.js', '../src/csv.js'].map(read).join('\n');
    expect(src).not.toMatch(/\{@html|innerHTML/);
    expect(src).not.toMatch(/medical|allerg|dietary|notes_sealed/i);
  });
  it('css: no raw colors, thin themed scrollbars, a 30rem layout', () => {
    const css = read('../components/reports.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
  });
});
