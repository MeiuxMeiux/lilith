// First-run setup: token from the fragment only, mocked creation ceremony, recovery codes
// behind a gate keyboard cannot skip, then the second-device nudge. Fixture: "Nocturne".
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { ERRORS, URLS } from '../src/auth.js';
import { cleanup, key, settle } from '../../../kit/test/helpers.js';
import { json, server } from './mock.js';

const TOKEN = 'nocturne-setup-token-0123456789';
const CODES = ['nocturne-aaaa-1111', 'nocturne-bbbb-2222'];
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };
const buf = (b) => new Uint8Array(b).buffer;
const attestation = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { attestationObject: buf([2]), clientDataJSON: buf([3]) } });
const btn = (root, text) => [...root.querySelectorAll('li-button')].find((b) => b.textContent.trim() === text);
let s, create;

beforeEach(() => {
  history.replaceState(null, '', `/admin/setup#${TOKEN}`);
  create = vi.fn(async () => attestation());
  vi.stubGlobal('PublicKeyCredential', class {});
  vi.stubGlobal('navigator', { ...navigator, credentials: { create, get: vi.fn() } });
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount(recovery = () => json({ set: 's1', codes: CODES })) {
  s = server({
    [`POST ${URLS.setupBegin}`]: () => json({ challenge: 'c1', options: { publicKey: { challenge: 'AQID', rp: { name: 'Nocturne' }, user: { id: 'BAU', name: 'owner', displayName: 'Nocturne Owner' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }] } } }),
    [`POST ${URLS.setupFinish}`]: () => json({ ok: true, csrf: 'tok-2' }, 200, { 'x-csrf-token': 'tok-2' }),
    [`POST ${URLS.recovery}`]: recovery,
  });
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
const setup = (el) => el.shadowRoot.querySelector('li-admin-setup')?.shadowRoot;
async function start(el) {
  const input = setup(el).querySelector('li-input');
  const field = input.shadowRoot.querySelector('input');
  field.value = 'Nocturne Owner';
  field.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
  btn(setup(el), 'Create passkey').click();
  await wait();
}

describe('first-run setup', () => {
  it('happy path: passkey, codes once behind the gate, nudge, then the shell', async () => {
    const el = await mount();
    expect(s.calls.length).toBe(0); // no nav fetch while setting up
    await start(el);
    expect(create).toHaveBeenCalledTimes(1);
    expect(s.calls.map((c) => c.url)).toEqual([URLS.setupBegin, URLS.setupFinish, URLS.recovery]);
    expect(s.calls[0].body).toEqual({ token: TOKEN, name: 'Nocturne Owner' });
    expect(s.calls[1].body).toMatchObject({ challenge: 'c1', credential: { rawId: 'AQ', response: { attestationObject: 'Ag', clientDataJSON: 'Aw' } } });
    expect(s.calls[2].headers.get('x-csrf-token')).toBe('tok-2');
    const codes = [...setup(el).querySelectorAll('.codes code')].map((c) => c.textContent);
    expect(codes).toEqual(CODES);
    const check = setup(el).querySelector('li-check');
    await key(check.shadowRoot.querySelector('[role=checkbox]'), ' ');
    await wait();
    btn(setup(el), 'I saved them').click();
    await wait();
    expect(setup(el).querySelector('h1').textContent).toBe('Add a second device');
    expect(setup(el).textContent).not.toContain(CODES[0]);
    btn(setup(el), 'Later').click();
    await wait();
    expect(setup(el)).toBeUndefined();
    expect(location.pathname).toBe('/admin/');
    expect(el.shadowRoot.querySelector('.product').textContent).toBe('Nocturne');
  });

  it('the token never appears in a query string, request URL or the address bar', async () => {
    const el = await mount();
    expect(location.href).not.toContain(TOKEN);
    await start(el);
    for (const c of s.calls) {
      expect(c.url).not.toContain(TOKEN);
      expect(c.url).not.toContain('?');
    }
    expect(s.calls.filter((c) => JSON.stringify(c.body).includes(TOKEN)).map((c) => c.url)).toEqual([URLS.setupBegin]);
  });

  it('the codes screen cannot be skipped by keyboard', async () => {
    const el = await mount();
    await start(el);
    const root = setup(el);
    const gate = btn(root, 'I saved them');
    expect(gate.hasAttribute('disabled')).toBe(true);
    const host = el.shadowRoot.querySelector('li-admin-setup');
    for (const k of ['Escape', 'Enter', 'Tab']) {
      await key(host, k);
      await key(gate, k);
      await key(root.querySelector('li-check').shadowRoot.querySelector('[role=checkbox]'), k === 'Tab' ? 'Enter' : k);
    }
    gate.click();
    gate.shadowRoot.querySelector('button').click();
    await wait();
    expect(setup(el).querySelector('h1').textContent).toBe('Save your recovery codes');
    expect([...setup(el).querySelectorAll('.codes code')].length).toBe(2);
    expect(el.shadowRoot.querySelector('.shell')).toBeNull();
  });

  it('a cancelled prompt changes nothing: no finish, same step, plain words', async () => {
    create.mockRejectedValueOnce(Object.assign(new Error('x'), { name: 'NotAllowedError' }));
    const el = await mount();
    await start(el);
    expect(s.calls.map((c) => c.url)).toEqual([URLS.setupBegin]);
    expect(setup(el).querySelector('h1').textContent).toBe('Set up the owner account');
    expect(setup(el).querySelector('.err').textContent).toBe(ERRORS.NotAllowedError);
  });

  it('a missing token or dead link explains what to do', async () => {
    history.replaceState(null, '', '/admin/setup');
    let el = await mount();
    expect(setup(el).querySelector('.err').textContent).toBe(ERRORS.no_token);
    cleanup();
    history.replaceState(null, '', `/admin/setup#${TOKEN}`);
    el = await mount();
    s.fetch = async () => json({ error: 'setup_link_dead' }, 410);
    vi.stubGlobal('fetch', s.fetch);
    await start(el);
    expect(setup(el).querySelector('.err').textContent).toBe(ERRORS.setup_link_dead);
  });

  it('a failed codes request is shown, not skipped, and Try again makes them', async () => {
    let n = 0;
    const el = await mount(() => (n++ ? json({ set: 's1', codes: CODES }) : json({ error: 'step_up_required' }, 401)));
    await start(el);
    expect(setup(el).querySelector('h1').textContent).toBe('Recovery codes not made yet');
    expect(setup(el).querySelector('.err').textContent).toBe(ERRORS.codes_failed);
    btn(setup(el), 'Try again').click();
    await wait();
    expect(create).toHaveBeenCalledTimes(1); // the passkey ceremony is never repeated
    expect(setup(el).querySelector('h1').textContent).toBe('Save your recovery codes');
    expect([...setup(el).querySelectorAll('.codes code')].map((c) => c.textContent)).toEqual(CODES);
  });
});
