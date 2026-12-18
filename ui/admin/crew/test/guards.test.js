import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, fire, mount } from './helpers.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');

describe('li-admin-crew guards', () => {
  it('renders li-* only: no <style>, no style=, no native controls', async () => {
    const { el } = await mount();
    const bad = 'style, [style], select, button, input, textarea';
    await act(el, 'add-cert', '[data-member="m1"]');
    expect(el.shadowRoot.querySelector(bad)).toBeNull();
    await fire(el.shadowRoot.querySelector('[data-field="view"]'), { value: 'runs' });
    await fire(el.shadowRoot.querySelector('[data-run="n1"] [data-field="member"]'), { value: 'm3' });
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea')).toBeNull();
    await fire(el.shadowRoot.querySelector('[data-field="view"]'), { value: 'rules' });
    expect(el.shadowRoot.querySelector('[data-rules]')).not.toBeNull();
    expect(el.shadowRoot.querySelector(bad)).toBeNull();
  });
  it('source has no raw HTML sink, no raw colors, a 30rem layout', () => {
    for (const f of ['Crew', 'Roster', 'Runs', 'MemberEdit', 'Rules']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML/);
    const css = read('../components/crew.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
  });
});
