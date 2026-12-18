// Member sign-in island (happy-dom): fragment token redeem (cleared from the bar first), the
// neutral request answer, refusals in plain words, safe next path, no native choice controls.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import signIn, { emailOk, nextOf, tokenOf } from '../sign-in.js';

const TOK = 'ab12'.repeat(16);
let calls, routes;
const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const loc = (hash = '') => ({ hash, pathname: '/sign-in', search: '', assign: vi.fn() });
beforeEach(() => {
  calls = [];
  routes = {
    '/admin/api/auth/magic': () => json({ ok: true, message: 'If that address has an account, a sign-in link is on its way.' }, 202),
    '/admin/api/auth/magic/redeem': () => json({ ok: true }),
  };
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    calls.push({ url: String(url), method: init.method, body: init.body && JSON.parse(init.body) });
    return routes[String(url)]();
  });
  history.replaceState = vi.fn();
  document.body.innerHTML = '<section data-island="sign-in" data-next="/me"><p>Sign in with the link we email you.</p></section>';
});
afterEach(() => { document.body.innerHTML = ''; });
const el = () => document.querySelector('[data-island]');
const flush = async () => { for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0)); };
const submit = async (email) => {
  el().querySelector('input').value = email;
  el().querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
  await flush();
};

describe('pure helpers', () => {
  it('takes only a well-formed fragment token', () => {
    expect(tokenOf(`#${TOK}`)).toBe(TOK);
    expect(tokenOf('#short')).toBe('');
    expect(tokenOf('#<script>alert(1)</script>xxxxxxxxxx')).toBe('');
    expect(tokenOf('')).toBe('');
  });
  it('keeps next on this site', () => {
    expect(nextOf('/me/seats')).toBe('/me/seats');
    expect(nextOf('//evil.example')).toBe('/me');
    expect(nextOf('https://evil.example')).toBe('/me');
    expect(nextOf(undefined)).toBe('/me');
  });
  it('checks an address loosely', () => {
    expect(emailOk('wren@nocturne.test')).toBe(true);
    expect(emailOk('wren')).toBe(false);
  });
});

describe('link redeem', () => {
  it('clears the fragment, redeems once and goes to next', async () => {
    const l = loc(`#${TOK}`);
    const api = await signIn(el(), l);
    expect(history.replaceState).toHaveBeenCalledWith(null, '', '/sign-in');
    expect(calls).toEqual([{ url: '/admin/api/auth/magic/redeem', method: 'POST', body: { token: TOK } }]);
    expect(api.state).toBe('signed-in');
    expect(l.assign).toHaveBeenCalledWith('/me');
  });
  it('a spent link says so and offers the form', async () => {
    routes['/admin/api/auth/magic/redeem'] = () => json({ error: 'bad_link' }, 401);
    const l = loc(`#${TOK}`);
    const api = await signIn(el(), l);
    expect(api.state).toBe('refused');
    expect(l.assign).not.toHaveBeenCalled();
    expect(el().querySelector('[role=status]').textContent).toMatch(/expired or was already used/);
    expect(el().querySelector('form')).not.toBeNull();
  });
  it('a junk fragment is never posted', async () => {
    await signIn(el(), loc('#nope'));
    expect(calls).toEqual([]);
    expect(history.replaceState).toHaveBeenCalled();
  });
});

describe('link request', () => {
  it('answers with the neutral text', async () => {
    await signIn(el(), loc());
    await submit(' wren@nocturne.test ');
    expect(calls).toEqual([{ url: '/admin/api/auth/magic', method: 'POST', body: { email: 'wren@nocturne.test' } }]);
    expect(el().dataset.state).toBe('sent');
    expect(el().querySelector('[role=status]').textContent).toMatch(/If that address has an account/);
  });
  it('refuses a bad address locally and a flood in plain words', async () => {
    await signIn(el(), loc());
    await submit('wren');
    expect(calls).toEqual([]);
    routes['/admin/api/auth/magic'] = () => json({ error: 'rate_limited' }, 429);
    await submit('wren@nocturne.test');
    expect(el().querySelector('[role=status]').textContent).toMatch(/Too many tries/);
  });
  it('offline is a plain sentence', async () => {
    globalThis.fetch = vi.fn(async () => { throw new TypeError('net'); });
    await signIn(el(), loc());
    await submit('wren@nocturne.test');
    expect(el().querySelector('[role=status]').textContent).toMatch(/offline/);
  });
  it('mounts once and uses no native choice controls', async () => {
    await signIn(el(), loc());
    expect(await signIn(el(), loc())).toBeNull();
    expect(el().querySelectorAll('select, input[type=date], input[type=time], input[type=file], input[type=checkbox], input[type=radio]').length).toBe(0);
  });
});
