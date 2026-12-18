// Member sign-up island (happy-dom): fields + floor, handle drawn from the name and re-drawn on
// handle_taken, passkey made then used to sign in, refusals in plain words, no native choice controls.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mountJoin, { ERR, handleOf, join, nextOf } from '../join.js';
import { b64 } from '../join-passkey.js';

const buf = (s) => new TextEncoder().encode(s).buffer;
const enc = (s) => b64.enc(buf(s));
const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const OPTS = { publicKey: { challenge: enc('chal'), user: { id: enc('uid'), name: 'x', displayName: 'x' }, excludeCredentials: [] } };
let calls, routes, nav;
beforeEach(() => {
  calls = [];
  let taken = 0;
  routes = {
    'GET /admin/api/auth/sign-up/begin': () => json({ fields: { _t: 't', _n: 'n', website: '' } }),
    'POST /admin/api/auth/sign-up/begin': () => (taken-- > 0 ? json({ error: 'handle_taken' }, 409) : json({ ok: true, challenge: 'C1', options: OPTS })),
    'POST /admin/api/auth/sign-up/finish': () => json({ ok: true, user: 'U1' }),
    'POST /admin/api/auth/sign-in/begin': () => json({ challenge: 'C2', options: { publicKey: { challenge: enc('c2') } } }),
    'POST /admin/api/auth/sign-in/finish': () => json({ ok: true, csrf: 'x' }),
  };
  routes.take = (n) => { taken = n; };
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    const k = `${init.method || 'GET'} ${url}`;
    calls.push({ k, body: init.body });
    return routes[k]();
  });
  const resp = { attestationObject: buf('att'), clientDataJSON: buf('cd'), authenticatorData: buf('ad'), signature: buf('sig'), userHandle: buf('uh') };
  nav = { credentials: { create: vi.fn(async () => ({ id: 'K', rawId: buf('K'), type: 'public-key', response: resp })),
    get: vi.fn(async () => ({ id: 'K', rawId: buf('K'), type: 'public-key', response: resp })) } };
  document.body.innerHTML = '<section data-island="join" data-next="/me"><p>Make an account.</p></section>';
});
afterEach(() => { document.body.innerHTML = ''; });
const flush = async () => { for (let i = 0; i < 12; i++) await new Promise((r) => setTimeout(r, 0)); };
const el = () => document.querySelector('[data-island]');
const g = () => ({ PublicKeyCredential: function P() {}, navigator: nav });

describe('helpers', () => {
  it('draws a valid handle from any name', () => {
    expect(handleOf('Wren Okafor-Lee', () => 0)).toBe('wren-okafor-lee-1000');
    expect(handleOf('Zoë', () => 0.5)).toBe('zoe-5500');
    expect(handleOf('李', () => 0)).toBe('guardian-1000');
    expect(handleOf('A very long name that goes on and on', () => 0)).toMatch(/^[a-z0-9-]{3,30}$/);
    expect(handleOf('---x---', () => 0)).toBe('guardian-1000');
  });
  it('keeps next on this site', () => {
    expect([nextOf('//evil.example'), nextOf('/me/x')]).toEqual(['/me', '/me/x']);
  });
});

describe('join()', () => {
  it('fields, form post, passkey, finish, sign-in', async () => {
    const r = await join({ name: 'Wren', email: 'wren@nocturne.test' }, { floor: 0, nav });
    expect(r).toEqual({ ok: true, signedIn: true });
    expect(calls.map((c) => c.k)).toEqual(['GET /admin/api/auth/sign-up/begin', 'POST /admin/api/auth/sign-up/begin',
      'POST /admin/api/auth/sign-up/finish', 'POST /admin/api/auth/sign-in/begin', 'POST /admin/api/auth/sign-in/finish']);
    const form = new URLSearchParams(calls[1].body);
    expect(form.get('_t')).toBe('t');
    expect(form.get('website')).toBe('');
    expect(form.get('display_name')).toBe('Wren');
    expect(form.get('handle')).toMatch(/^wren-\d{4}$/);
    expect(JSON.parse(calls[2].body).challenge).toBe('C1');
    expect(JSON.parse(calls[4].body).credential.response.signature).toBe(enc('sig'));
  });
  it('re-draws the handle when taken', async () => {
    routes.take(2);
    const r = await join({ name: 'Wren', email: 'w@n.test' }, { floor: 0, nav });
    expect(r.ok).toBe(true);
    expect(calls.filter((c) => c.k === 'GET /admin/api/auth/sign-up/begin')).toHaveLength(3);
  });
  it('waits out the form floor', async () => {
    let t = 0;
    vi.useFakeTimers();
    const p = join({ name: 'Wren', email: 'w@n.test' }, { floor: 2300, nav, now: () => t });
    await vi.advanceTimersByTimeAsync(0);
    expect(calls.some((c) => c.k === 'POST /admin/api/auth/sign-up/begin')).toBe(false);
    t = 2300;
    await vi.advanceTimersByTimeAsync(2300);
    vi.useRealTimers();
    expect((await p).ok).toBe(true);
  });
  it('sign-up closed, cancelled passkey, refused finish', async () => {
    routes['GET /admin/api/auth/sign-up/begin'] = () => json({ error: 'not_found' }, 404);
    expect((await join({ name: 'W', email: 'w@n.test' }, { floor: 0, nav })).t).toBe(ERR.not_found);
    routes['GET /admin/api/auth/sign-up/begin'] = () => json({ fields: {} });
    nav.credentials.create = vi.fn(async () => { throw Object.assign(new Error('x'), { name: 'NotAllowedError' }); });
    expect((await join({ name: 'W', email: 'w@n.test' }, { floor: 0, nav })).t).toBe(ERR.cancelled);
  });
  it('a finish lost to 429 keeps the passkey: the next press only re-sends finish', async () => {
    let n = 0;
    routes['POST /admin/api/auth/sign-up/finish'] = () => (n++ === 0 ? json({ error: 'rate_limited' }, 429) : json({ ok: true, user: 'U1' }));
    const r1 = await join({ name: 'W', email: 'w@n.test' }, { floor: 0, nav });
    expect(r1).toMatchObject({ ok: false, t: ERR.rate_limited });
    expect(r1.pending.challenge).toBe('C1');
    calls = [];
    expect(await join({ name: 'W', email: 'w@n.test' }, { floor: 0, nav, pending: r1.pending })).toEqual({ ok: true, signedIn: true });
    expect(calls[0].k).toBe('POST /admin/api/auth/sign-up/finish');
    expect(nav.credentials.create).toHaveBeenCalledTimes(1);
  });
  it('the floor counts from when the fields were handed out', async () => {
    let t = 1000;
    vi.useFakeTimers();
    const p = join({ name: 'W', email: 'w@n.test' }, { floor: 2300, nav, now: () => t, pre: { ok: true, j: { fields: {} }, at: 0 } });
    await vi.advanceTimersByTimeAsync(0);
    expect(calls.map((c) => c.k)).toEqual([]);
    t = 2300;
    await vi.advanceTimersByTimeAsync(1300);
    vi.useRealTimers();
    expect((await p).ok).toBe(true);
  });
  it('account made but sign-in skipped is still ok', async () => {
    nav.credentials.get = vi.fn(async () => { throw Object.assign(new Error('x'), { name: 'NotAllowedError' }); });
    expect(await join({ name: 'W', email: 'w@n.test' }, { floor: 0, nav })).toEqual({ ok: true, signedIn: false });
  });
});

describe('island', () => {
  it('renders text inputs + a button, no native choice controls', async () => {
    await mountJoin(el(), { assign: vi.fn() }, undefined, { g: g() });
    expect(el().querySelectorAll('input').length).toBe(2);
    expect(el().querySelector('select, input[type=checkbox], input[type=radio], input[type=date], input[type=file]')).toBeNull();
    expect(el().querySelector('a').getAttribute('href')).toBe('/sign-in');
  });
  it('checks fields, then goes to next when signed in', async () => {
    const go = vi.fn();
    await mountJoin(el(), {}, go, { g: g(), nav, floor: 0 });
    el().querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
    expect(el().querySelector('[role=status]').textContent).toBe(ERR.bad_name);
    el().querySelector('.li-jn-name').value = 'Wren';
    el().querySelector('.li-jn-email').value = 'wren@nocturne.test';
    el().querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
    await flush();
    expect(go).toHaveBeenCalledWith('/me');
    expect(el().dataset.state).toBe('signed-in');
  });
  it('a page view asks nothing; first focus asks the fields; closed says so, no form', async () => {
    routes['GET /admin/api/auth/sign-up/begin'] = () => json({ error: 'not_found' }, 404);
    expect((await mountJoin(el(), {}, vi.fn(), { g: g() })).state).toBe('ready');
    expect(calls).toEqual([]);
    el().querySelector('.li-jn-name').dispatchEvent(new Event('focus'));
    await flush();
    expect(el().dataset.state).toBe('closed');
    expect([el().querySelector('form'), el().textContent.includes(ERR.not_found)]).toEqual([null, true]);
  });
  it('says so when the browser has no passkeys', async () => {
    const r = await mountJoin(el(), {}, vi.fn(), { g: {} });
    expect(r.state).toBe('unsupported');
    expect(el().textContent).toContain(ERR.unsupported);
  });
});
