// W3-03b public add-a-passkey modes: /admin/link (and /admin/add-device) with the token in
// the fragment, /admin/recover with a typed code. No session is made; sign-in follows with
// the new passkey. Fixture product "Nocturne".
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { ERRORS, URLS } from '../src/auth.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { json, server } from './mock.js';

const TOKEN = '5f'.repeat(32);
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };
const buf = (b) => new Uint8Array(b).buffer;
const attestation = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { attestationObject: buf([2]), clientDataJSON: buf([3]) } });
const assertion = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { authenticatorData: buf([4]), clientDataJSON: buf([5]), signature: buf([6]), userHandle: null } });
const options = { publicKey: { challenge: 'AQID', rp: { name: 'Nocturne' }, user: { id: 'BAU', name: 'ada', displayName: 'Ada' }, pubKeyCredParams: [] } };
const started = () => json({ challenge: 'c7', options });
const btn = (root, text) => [...root.querySelectorAll('li-button')].find((b) => b.textContent.trim() === text);
const redeem = (el) => el.shadowRoot.querySelector('li-admin-redeem')?.shadowRoot;
const signIn = (el) => el.shadowRoot.querySelector('li-admin-sign-in')?.shadowRoot;
let s, create, get;

beforeEach(() => {
  create = vi.fn(async () => attestation());
  get = vi.fn(async () => assertion());
  vi.stubGlobal('PublicKeyCredential', class {});
  vi.stubGlobal('navigator', { ...navigator, credentials: { create, get } });
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount(path, routes = {}) {
  history.replaceState(null, '', path);
  s = server({
    [`POST ${URLS.linkBegin}`]: started,
    [`POST ${URLS.linkFinish}`]: () => json({ ok: true, id: 'pk2' }),
    [`POST ${URLS.recoverBegin}`]: started,
    [`POST ${URLS.recoverFinish}`]: () => json({ ok: true, id: 'pk3' }),
    [`POST ${URLS.signInBegin}`]: () => json({ challenge: 'c8', options: { publicKey: { challenge: 'AQID' } } }),
    [`POST ${URLS.signInFinish}`]: () => json({ ok: true, csrf: 'tok-9' }),
    ...routes,
  });
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
async function type(root, label, text) {
  const input = [...root.querySelectorAll('li-input')].find((i) => i.getAttribute('label') === label || i.label === label);
  const field = input.shadowRoot.querySelector('input');
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
const press = async (root, text) => (btn(root, text).shadowRoot.querySelector('button').click(), await wait());

describe('link mode', () => {
  for (const path of ['/admin/link', '/admin/add-device']) {
    it(`${path}: token from the fragment only, wiped, redeemed once, then sign-in`, async () => {
      const el = await mount(`${path}#${TOKEN}`);
      expect(location.href).not.toContain(TOKEN);
      expect(s.calls).toHaveLength(0); // no nav fetch, no session probe
      expect(redeem(el).querySelector('h1').textContent).toBe('Add this device');
      await type(redeem(el), 'Name for this passkey', 'Nocturne phone');
      await press(redeem(el), 'Create passkey');
      expect(create).toHaveBeenCalledTimes(1);
      expect(s.calls.map((c) => c.url)).toEqual([URLS.linkBegin, URLS.linkFinish]);
      expect(s.calls[0].body).toEqual({ token: TOKEN });
      expect(s.calls[1].body).toMatchObject({ challenge: 'c7', label: 'Nocturne phone', credential: { rawId: 'AQ' } });
      for (const c of s.calls) expect(c.url).not.toContain(TOKEN);
      expect(redeem(el).querySelector('h1').textContent).toBe('Passkey added');
      await press(redeem(el), 'Sign in with it');
      expect(location.pathname).toBe('/admin/');
      expect(signIn(el).querySelector('h1').textContent).toMatch(/^Sign in/);
      expect(el.shadowRoot.querySelector('.shell')).toBeNull();
    });
  }

  it('a missing token explains what to do and cannot start', async () => {
    const el = await mount('/admin/link');
    expect(redeem(el).querySelector('.err').textContent).toBe(ERRORS.no_link);
    expect(btn(redeem(el), 'Create passkey').hasAttribute('disabled')).toBe(true);
  });

  it('dead, unknown and busy links say so in plain words', async () => {
    for (const [status, msg] of [[410, ERRORS.link_dead], [404, ERRORS.link_unknown], [409, ERRORS.link_busy]]) {
      const el = await mount(`/admin/link#${TOKEN}`, { [`POST ${URLS.linkBegin}`]: () => json({ error: 'x' }, status) });
      await press(redeem(el), 'Create passkey');
      expect(redeem(el).querySelector('.err').textContent).toBe(msg);
      expect(create).not.toHaveBeenCalled();
      cleanup();
    }
  });
});

describe('recover mode', () => {
  it('code -> add passkey -> sign in with it -> account screen', async () => {
    const el = await mount('/admin/recover');
    const root = redeem(el);
    expect(root.querySelector('h1').textContent).toBe('Recover with a code');
    expect(btn(root, 'Create passkey').hasAttribute('disabled')).toBe(true);
    await type(root, 'Recovery code', '  ABCDE-FGHJK-MNPQR-STVWX ');
    await press(root, 'Create passkey');
    expect(s.calls.map((c) => c.url)).toEqual([URLS.recoverBegin, URLS.recoverFinish]);
    expect(s.calls[0].body).toEqual({ code: 'ABCDE-FGHJK-MNPQR-STVWX' });
    expect(s.calls[1].body.label).toBe('recovered passkey');
    expect(root.textContent).not.toContain('ABCDE-FGHJK');
    await press(root, 'Sign in with it');
    await press(signIn(el), 'Sign in with a passkey');
    expect(get).toHaveBeenCalledTimes(1);
    await wait();
    expect(el.shadowRoot.querySelector('.shell')).not.toBeNull();
    expect(location.hash).toBe('#/p/account');
  });

  it('a bad or busy code, or too many tries, changes nothing and explains', async () => {
    for (const [status, msg] of [[401, ERRORS.bad_code], [409, ERRORS.code_busy], [429, ERRORS.too_many]]) {
      const el = await mount('/admin/recover', { [`POST ${URLS.recoverBegin}`]: () => json({ error: 'x' }, status) });
      await type(redeem(el), 'Recovery code', 'WRONG-CODE');
      await press(redeem(el), 'Create passkey');
      expect(redeem(el).querySelector('.err').textContent).toBe(msg);
      expect(redeem(el).querySelector('h1').textContent).toBe('Recover with a code');
      cleanup();
    }
  });

  it('a signed-in browser sends its CSRF token with the public calls', async () => {
    const meta = Object.assign(document.createElement('meta'), { name: 'csrf-token', content: 'tok-5' });
    document.head.append(meta);
    const el = await mount('/admin/recover');
    await type(redeem(el), 'Recovery code', 'ABCDE');
    await press(redeem(el), 'Create passkey');
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('tok-5');
    meta.remove();
  });
});
