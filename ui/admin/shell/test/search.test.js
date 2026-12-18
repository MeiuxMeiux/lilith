// W4-10b searcher (fake timers): nothing fetched below 2 chars, 200 ms debounce, a newer query
// aborts the stale request (at most one in flight), 403 hides, other errors are one quiet line.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { IDLE, QUIET, rows, safe, searcher } from '../src/search.js';
import { found, parse } from '../src/palette.js';
import { client } from '../src/api.js';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

function fake() {
  const calls = [];
  const json = vi.fn((url, init) => new Promise((res, rej) => {
    const c = { url, init, res, rej, aborted: false };
    init.signal.addEventListener('abort', () => ((c.aborted = true), rej(new DOMException('aborted', 'AbortError'))));
    calls.push(c);
  }));
  const states = [];
  return { calls, json, states, s: searcher((x) => states.push(x), { json }) };
}
const flush = () => vi.advanceTimersByTimeAsync(0);

describe('searcher', () => {
  it('q < 2 chars is nav-only: no request, idle state', async () => {
    const f = fake();
    f.s.query('a');
    f.s.query(' b ');
    await vi.advanceTimersByTimeAsync(1000);
    expect(f.json).not.toHaveBeenCalled();
    expect(f.states.at(-1)).toBe(IDLE);
  });

  it('debounces 200 ms, aborts the stale request, at most one in flight', async () => {
    const f = fake();
    f.s.query('ev');
    await vi.advanceTimersByTimeAsync(199);
    f.s.query('eve');
    await vi.advanceTimersByTimeAsync(199);
    expect(f.json).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(f.calls.map((c) => c.url)).toEqual(['/admin/api/search?q=eve']);
    f.s.query('even t');
    expect(f.calls[0].aborted).toBe(true);
    expect(f.s.busy()).toBe(false);
    await vi.advanceTimersByTimeAsync(200);
    expect(f.calls[1].url).toBe('/admin/api/search?q=even%20t');
    expect(f.calls.filter((c) => !c.aborted)).toHaveLength(1);
    f.calls[0].res({ hits: [{ title: 'stale', url: '/x' }] });
    f.calls[1].res({ hits: [{ title: 'Even', snippet: 'a <b>', url: '/p/x' }] });
    await flush();
    expect(f.states.at(-1)).toEqual({ hits: [{ value: 'url:/p/x', title: 'Even', snippet: 'a <b>' }], error: '' });
    expect(f.states.some((s) => s.hits?.[0]?.title === 'stale')).toBe(false);
  });

  it('403 hides the group silently; other errors are one quiet line; stop resets', async () => {
    const f = fake();
    f.s.query('ev');
    await vi.advanceTimersByTimeAsync(200);
    f.calls[0].rej(Object.assign(new Error('x'), { status: 403 }));
    await flush();
    expect(f.states.at(-1)).toEqual(IDLE);
    f.s.query('evx');
    await vi.advanceTimersByTimeAsync(200);
    f.calls[1].rej(Object.assign(new Error('x'), { status: 500 }));
    await flush();
    expect(f.states.at(-1)).toEqual({ hits: [], error: QUIET });
    expect(found(f.states.at(-1))).toEqual([{ value: ':none', title: QUIET, snippet: '' }]);
    f.s.stop();
    expect(f.states.at(-1)).toBe(IDLE);
  });

  it('long queries are capped at 200 chars (the server 422s past that)', async () => {
    const f = fake();
    f.s.query('x'.repeat(300));
    await vi.advanceTimersByTimeAsync(200);
    expect(decodeURIComponent(f.calls[0].url.split('q=')[1])).toHaveLength(200);
  });

  it('api client passes a caller abort through unchanged (not a network error)', async () => {
    const fetch = (_u, init) => new Promise((_r, rej) => init.signal.addEventListener('abort', () => rej(new DOMException('a', 'AbortError'))));
    const c = new AbortController();
    const p = client({ fetch }).json('/admin/api/search?q=ev', { signal: c.signal });
    c.abort();
    await expect(p).rejects.toMatchObject({ name: 'AbortError' });
  });
});

describe('helpers', () => {
  it('rows tolerate junk; safe allows http(s) only; parse keeps url colons', () => {
    expect(rows(null)).toEqual([]);
    expect(rows({ hits: [{ url: '/a' }] })[0]).toEqual({ value: 'url:/a', title: '/a', snippet: '' });
    expect(safe('javascript:alert(1)')).toBe('');
    expect(safe('data:text/html,x')).toBe('');
    expect(safe('/p/community/c/1#c-2', 'https://n.test/admin')).toBe('https://n.test/p/community/c/1#c-2');
    expect(parse('url:https://n.test/a:b')).toEqual(['url', 'https://n.test/a:b']);
    expect(parse('go:e1')).toEqual(['go', 'e1']);
    expect(parse(':rail')).toEqual(['rail', '']);
  });
});
