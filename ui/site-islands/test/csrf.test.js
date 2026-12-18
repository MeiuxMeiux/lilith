// csrf(): the server-rendered data-csrf wins; else one GET /skin/feedback per page, kept on the
// element; a signed-out '' is not cached, so the next call asks again.
import { describe, it, expect, vi, beforeEach } from 'vitest';

let csrf;
beforeEach(async () => { vi.resetModules(); ({ csrf } = await import('../csrf.js')); });
const answer = (body, ok = true) => (globalThis.fetch = vi.fn(async () => ({ ok, json: async () => body })));
const el = (attrs = '') => { document.body.innerHTML = `<section ${attrs}></section>`; return document.body.firstChild; };

describe('site island csrf', () => {
  it('uses data-csrf without a request', async () => {
    answer({ csrf: 'x' });
    expect(await csrf(el('data-csrf="tok"'))).toBe('tok');
    expect(fetch).not.toHaveBeenCalled();
  });
  it('asks /skin/feedback once and keeps the token on the element', async () => {
    answer({ csrf: 'sess' });
    const a = el(), b = document.createElement('section');
    expect(await csrf(a)).toBe('sess');
    expect(await csrf(b)).toBe('sess');
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch.mock.calls[0][0]).toBe('/skin/feedback');
    expect(a.dataset.csrf).toBe('sess');
  });
  it('does not cache a signed-out or failed answer', async () => {
    answer({ csrf: '' });
    expect(await csrf(el())).toBe('');
    answer({}, false);
    expect(await csrf(el())).toBe('');
    expect(fetch).toHaveBeenCalledTimes(1);
    globalThis.fetch = vi.fn(async () => { throw new Error('offline'); });
    expect(await csrf(el())).toBe('');
  });
});
