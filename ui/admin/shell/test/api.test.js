import { describe, expect, it, vi } from 'vitest';
import { client, MESSAGES } from '../src/api.js';
import { json, server, stepUpRequired } from './mock.js';

describe('admin api client', () => {
  it('sends the CSRF header on mutating requests only, and adopts a rotated token', async () => {
    let tok = 't1';
    const s = server({ 'POST /x': () => json({ ok: 1 }, 200, { 'x-csrf-token': 't2' }) });
    const c = client({ fetch: s.fetch, csrf: () => tok, onCsrf: (t) => (tok = t) });
    await c.get('/admin/api/nav');
    await c.post('/x', {});
    await c.post('/x', {});
    expect(s.calls.map((r) => r.headers.get('x-csrf-token'))).toEqual([null, 't1', 't2']);
  });

  it('a 401 step-up hint runs stepUp then retries exactly once', async () => {
    let n = 0;
    const s = server({ 'POST /keys': () => (n++ ? json({ ok: true }) : stepUpRequired()) });
    const stepUp = vi.fn(async () => true);
    expect(await client({ fetch: s.fetch, stepUp }).post('/keys', { a: 1 })).toEqual({ ok: true });
    expect(stepUp).toHaveBeenCalledTimes(1);
    expect(s.calls.length).toBe(2);
    expect(s.calls[1].body).toEqual({ a: 1 });
  });

  it('never loops: a second step-up 401 after the retry is an error', async () => {
    const s = server({ 'POST /keys': stepUpRequired });
    const stepUp = vi.fn(async () => true);
    await expect(client({ fetch: s.fetch, stepUp }).post('/keys', {})).rejects.toMatchObject({ kind: 'step_up' });
    expect(stepUp).toHaveBeenCalledTimes(1);
    expect(s.calls.length).toBe(2);
  });

  it('cancelled step-up does not retry', async () => {
    const s = server({ 'POST /keys': stepUpRequired });
    await expect(client({ fetch: s.fetch, stepUp: async () => false }).post('/keys', {}))
      .rejects.toMatchObject({ kind: 'step_up_cancelled', message: MESSAGES.step_up_cancelled });
    expect(s.calls.length).toBe(1);
  });

  it('403 csrf and plain 401 map to clear typed errors; no step-up without the hint', async () => {
    const stepUp = vi.fn(async () => true);
    const s = server({
      'POST /a': () => json({ error: 'csrf' }, 403),
      'GET /b': () => json({ error: 'sign_in_required' }, 401),
      'GET /c': () => json({ error: 'nope' }, 500),
    });
    const c = client({ fetch: s.fetch, stepUp });
    await expect(c.post('/a', {})).rejects.toMatchObject({ kind: 'csrf', status: 403, message: MESSAGES.csrf });
    await expect(c.get('/b')).rejects.toMatchObject({ kind: 'sign_in' });
    await expect(c.get('/c')).rejects.toMatchObject({ kind: 'http', status: 500 });
    expect(stepUp).not.toHaveBeenCalled();
  });

  it('network failure is a typed error', async () => {
    const c = client({ fetch: async () => { throw new TypeError('down'); } });
    await expect(c.get('/x')).rejects.toMatchObject({ kind: 'network' });
  });

  it('an http error keeps the server JSON on body (null when the body is not JSON)', async () => {
    const s = server({
      'POST /lock': () => json({ error: 'locked', holder: 'm-ivy', expires_at: 9 }, 409),
      'GET /gone': () => new Response('nope', { status: 404 }),
    });
    const c = client({ fetch: s.fetch });
    await expect(c.post('/lock', {})).rejects.toMatchObject({ kind: 'http', status: 409, body: { holder: 'm-ivy', expires_at: 9 } });
    await expect(c.get('/gone')).rejects.toMatchObject({ kind: 'http', status: 404, body: null });
  });
});
