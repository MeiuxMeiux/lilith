// W4-04f: the queue's server excerpt is shown as literal text; markup-looking input never
// becomes an element; the client cap never splits a multibyte character.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount, q } from './helpers.js';
import { excerpt } from '../src/api.js';

afterEach(() => cleanup());
const row = (comment, ex) => ({ comment, node: 'post-nocturne-9', author: 'm-ash', held: true, open_flags: 0, reasons: [], excerpt: ex });

describe('li-admin-community excerpt', () => {
  it('shows the server excerpt as text, no element created', async () => {
    const hostile = 'Nocturne <img src=x onerror="window.pwned=1"> <script>x()</script>';
    const { el } = await mount({ items: [row('c9', hostile)] });
    const p = q(el, '[data-item="c9"] [data-excerpt]');
    expect(p.textContent).toBe(hostile);
    expect(p.children.length).toBe(0);
    expect(el.shadowRoot.querySelector('img, script')).toBeNull();
    expect(window.pwned).toBeUndefined();
  });

  it('an empty excerpt reads "(no text)" without the comment id', async () => {
    const { el } = await mount({ items: [row('c9', '')] });
    const p = q(el, '[data-item="c9"] [data-excerpt]');
    expect(p.textContent).toBe('(no text)');
    expect(p.textContent).not.toContain('c9');
  });

  it('cap counts code points and keeps a server-capped 200-char excerpt whole', () => {
    const moon = '🌙'.repeat(200);
    expect(excerpt(moon)).toBe(moon);
    const cut = excerpt('🌙'.repeat(201));
    expect(Array.from(cut).length).toBe(200);
    expect(cut.endsWith('🌙…')).toBe(true);
    expect(excerpt('a  b\n\tc')).toBe('a b c');
  });
});
