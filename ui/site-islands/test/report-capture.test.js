// report capture (feedback kit): last 50 console lines + 20 failed request paths (no body,
// header or query), the scrubber runs before send, the reporter sees and can drop every item.
import { describe, expect, it, vi } from 'vitest';
import { capture, install, MAX_CONSOLE, MAX_REQUESTS, pathOf, review, scrub } from '../report-capture.js';

describe('scrub', () => {
  it('hides tokens, keys, emails, card numbers and query strings', () => {
    const s = scrub('Bearer abc.def-123 token=s3cr3t {"password":"hunter2"} mail a.b@ex.com 4111 1111 1111 1111 https://x.test/p?q=1#h');
    for (const bad of ['abc.def-123', 's3cr3t', 'hunter2', 'a.b@ex.com', '4111', 'q=1']) expect(s).not.toContain(bad);
    expect(s).toContain('https://x.test/p');
  });
  it('hides JWTs and long opaque blobs, cuts long lines and control chars', () => {
    expect(scrub('eyJhbGciOi.eyJzdWIiOiIx.c2lnbmF0dXJl')).toBe('[token]');
    expect(scrub('k ' + 'a'.repeat(64))).toBe('k [hex]');
    expect(scrub('x '.repeat(500)).length).toBe(300);
    expect(scrub('a\u0000b')).toBe('a b');
  });
});

describe('capture', () => {
  it('keeps only the last 50 console lines and 20 failed requests', () => {
    const c = capture();
    for (let i = 0; i < 80; i++) c.console([`e${i}`]);
    for (let i = 0; i < 30; i++) c.request('get', `/api/r${i}?secret=1`, 500);
    const items = c.items();
    expect(items.filter((x) => x.kind === 'console')).toHaveLength(MAX_CONSOLE);
    expect(items.filter((x) => x.kind === 'request')).toHaveLength(MAX_REQUESTS);
    expect(items[0].text).toBe('e30');
    expect(items.at(-1).text).toBe('GET 500 /api/r29');
    expect(c.payload()).not.toContain('secret');
  });
  it('keeps the path only and skips non-http URLs', () => {
    expect(pathOf('https://o.test/a/b?x=1#y')).toBe('/a/b');
    expect(pathOf('data:text/plain,hi')).toBe('');
  });
  it('drops an item the reporter removes, and it never reaches the payload', () => {
    const c = capture();
    c.console(['keep me']);
    c.console(['private thing']);
    c.drop(c.items()[1].id);
    expect(c.payload()).toBe('[console] keep me');
  });
});

describe('install', () => {
  it('records console.error, failed and thrown fetches, never bodies or headers; undo restores', async () => {
    const err = vi.fn();
    const f = vi.fn(async (u) => (String(u).includes('boom') ? Promise.reject(new Error('x')) : { ok: !String(u).includes('bad'), status: String(u).includes('bad') ? 404 : 200 }));
    const w = { console: { error: err }, fetch: f, addEventListener() {}, removeEventListener() {} };
    const c = capture();
    const undo = install(c, w);
    w.console.error('oops', new Error('fail'));
    await w.fetch('/ok');
    await w.fetch('/bad?token=z', { method: 'post', body: 'BODY', headers: { authorization: 'HDR' } });
    await expect(w.fetch('/boom')).rejects.toThrow();
    expect(err).toHaveBeenCalledOnce();
    const out = c.payload();
    expect(out).toContain('[console] oops Error: fail');
    expect(out).toContain('POST 404 /bad');
    expect(out).toContain('GET failed /boom');
    for (const bad of ['BODY', 'HDR', 'token', '/ok']) expect(out).not.toContain(bad);
    undo();
    expect(w.console.error).toBe(err);
    expect(w.fetch).toBe(f);
  });
});

describe('review', () => {
  it('lists every item with a Remove button that drops it', () => {
    const c = capture();
    c.console(['one']);
    c.request('GET', '/two', 503);
    const ul = document.createElement('ul');
    const changed = vi.fn();
    expect(review(ul, c, changed)).toBe(2);
    expect([...ul.querySelectorAll('code')].map((e) => e.textContent)).toEqual(['one', 'GET 503 /two']);
    ul.querySelector('button').click();
    expect(c.items()).toHaveLength(1);
    expect(ul.querySelectorAll('li')).toHaveLength(1);
    expect(changed).toHaveBeenCalledOnce();
  });
});
