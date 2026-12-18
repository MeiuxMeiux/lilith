import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, click, opened, q, qa, type } from './helpers.js';
import { STORY } from './mock.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const NAMES = ['Desk', 'Stories', 'Pitch', 'Story', 'Lock', 'Editor', 'Checklist', 'Links'];

describe('li-admin-desk guards', () => {
  it('headline and body are escaped text, never markup', async () => {
    const { el } = await opened({ perms: ['desk.review'] });
    expect(q(el, '[data-part="story"] [data-headline]').textContent).toBe('Nocturne opens <b>late</b>');
    expect(qa(el, '[data-body] [data-row]').map((n) => n.textContent)).toEqual(['Doors', '<script>window.pwned=1</script> at nine.', '[Image]']);
    expect(el.shadowRoot.querySelector('b, script')).toBeNull();
    expect(window.pwned).toBeUndefined();
  });

  it('edit saves text only, keeps other blocks, POSTs with CSRF', async () => {
    const { el, s } = await opened();
    await click(el, 'li-button[data-act="add-p"]');
    const rows = qa(el, 'li-input[data-field="row"]');
    rows.at(-1).value = '<i>Second</i> night.';
    rows.at(-1).dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await type(el, 'byline', 'm-oak');
    await act(el, 'save', '[data-part="editor"]');
    const [w] = s.writes();
    expect([w.url, w.headers.get('x-csrf-token'), w.body.byline]).toEqual(['/p/desk/stories/s1/edit', 'csrf-nocturne', 'm-oak']);
    expect(w.body.body.slice(0, 3)).toEqual(STORY.body);
    expect(w.body.body.at(-1)).toEqual({ kind: 'rich_text', spans: [{ text: '<i>Second</i> night.' }] });
    expect(q(el, '[data-saved]').textContent).toBe('Saved.');
  });

  it('renders li-* only: no <style>, no style=, no native controls', async () => {
    const { el } = await opened();
    await act(el, 'mint', '[data-part="links"]');
    expect(el.shadowRoot.querySelector('style, [style], select, button, input, textarea')).toBeNull();
  });

  it('sources have no raw HTML sink, no raw colors, themed scrollbars, a 360 px layout', () => {
    for (const n of NAMES) expect(read(`../components/${n}.svelte`)).not.toMatch(/\{@html|innerHTML|<style/);
    const css = read('../components/desk.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/scrollbar-color: var\(--li-border\)/);
    expect(css).toMatch(/max-width: 30rem/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});
