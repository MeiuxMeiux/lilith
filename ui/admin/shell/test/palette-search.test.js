// W4-10b palette Search group in the shell: nav entries first and instant, hits after them as text
// (never HTML), Enter on a hit opens its url, 403 hides the group, q < 2 never touches the network.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { DOC, wait } from './rail-fixture.js';
import { json, server } from './mock.js';

const EVIL = '<img src=x onerror=alert(1)>';
let s, status, searches;
beforeEach(() => {
  (localStorage.clear(), history.replaceState(null, '', '#'));
  (status = 200), (searches = []);
  s = server();
  s.nav = structuredClone(DOC);
  const base = s.fetch;
  vi.stubGlobal('fetch', (url, init) => {
    if (!String(url).startsWith('/admin/api/search')) return base(url, init);
    searches.push(String(url));
    return Promise.resolve(status === 200
      ? json({ kinds: ['content'], hits: [{ kind: 'content', id: '1', title: `Events ${EVIL}`, snippet: `night ${EVIL}`, url: '/events/opening' }] })
      : json({ error: 'forbidden' }, status));
  });
});
afterEach(() => (cleanup(), vi.useRealTimers(), vi.unstubAllGlobals()));

async function mount() {
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }));
  await wait();
  return el;
}
const pal = (el) => el.shadowRoot.querySelector('li-command-palette');
const field = (el) => pal(el).shadowRoot.querySelector('[role=combobox]');
const options = (el) => [...pal(el).shadowRoot.querySelectorAll('[role=option]')].map((o) => o.firstChild.textContent);
async function type(el, text, ms = 200) {
  field(el).value = text;
  field(el).dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
  await vi.advanceTimersByTimeAsync(ms);
  await wait();
}

describe('palette search group', () => {
  it('nav-only below 2 chars: instant nav hits, no search request', async () => {
    const el = await mount();
    await type(el, 'e', 1000);
    expect(searches).toEqual([]);
    expect(options(el)).toContain('Go to Events');
    expect(pal(el).shadowRoot.querySelector('.group')).toBeNull();
  });

  it('hits follow nav entries as escaped text; keyboard walks nav first; Enter opens the url', async () => {
    const el = await mount();
    await type(el, 'ev', 0);
    expect(options(el)[0]).toBe('Go to Events');
    expect(searches).toEqual([]);
    await vi.advanceTimersByTimeAsync(200);
    await wait();
    expect(searches).toEqual(['/admin/api/search?q=ev']);
    const opts = options(el);
    expect(opts.at(-1)).toBe(`Events ${EVIL}`);
    expect(opts.indexOf('Go to Events')).toBeLessThan(opts.length - 1);
    const sr = pal(el).shadowRoot;
    expect(sr.querySelector('.group').textContent).toBe('Search');
    expect(sr.querySelector('.detail').textContent).toBe(`night ${EVIL}`);
    expect(sr.querySelector('img')).toBeNull();
    const assign = vi.fn();
    vi.stubGlobal('location', { ...location, href: 'https://n.test/admin', assign });
    for (let i = 0; i < opts.length - 1; i++) await key(field(el), 'ArrowDown');
    expect(field(el).getAttribute('aria-activedescendant')).toBe(`o${opts.length - 1}`);
    await key(field(el), 'Enter');
    expect(assign).toHaveBeenCalledWith('https://n.test/events/opening');
  });

  it('403 (no searchable kinds) hides the group silently; 500 shows one quiet line', async () => {
    status = 403;
    const el = await mount();
    await type(el, 'ev');
    expect(searches).toHaveLength(1);
    expect(pal(el).shadowRoot.querySelector('.group')).toBeNull();
    expect(el.shadowRoot.querySelector('.alert').textContent).toBe('');
    status = 500;
    await type(el, 'eve');
    expect(options(el).at(-1)).toBe('Search is unavailable right now.');
    expect(options(el)[0]).toBe('Go to Events');
    expect(el.shadowRoot.querySelector('.alert').textContent).toBe('');
  });
});
