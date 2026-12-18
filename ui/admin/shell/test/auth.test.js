// Shell sign-in swap: an ApiError of kind sign_in shows li-admin-sign-in (no alert); a
// discoverable passkey assertion signs in and the shell comes back. Fixture: "Nocturne".
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { ERRORS, URLS } from '../src/auth.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { json, server } from './mock.js';

const wait = async (n = 8) => { for (let i = 0; i < n; i++) await settle(); };
const buf = (b) => new Uint8Array(b).buffer;
const assertion = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { authenticatorData: buf([2]), clientDataJSON: buf([3]), signature: buf([4]), userHandle: buf([5]) } });
const btn = (root, text) => [...root.querySelectorAll('li-button')].find((b) => b.textContent.trim() === text);
let s, signedIn, get;

beforeEach(() => {
  history.replaceState(null, '', '/admin/#');
  signedIn = false;
  get = vi.fn(async () => assertion());
  vi.stubGlobal('PublicKeyCredential', class {});
  vi.stubGlobal('navigator', { ...navigator, credentials: { get, create: vi.fn() } });
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount() {
  s = server({
    'GET /admin/api/nav': (_r, st) => (signedIn ? json(st.nav) : json({ error: 'sign_in_required' }, 401)),
    [`POST ${URLS.signInBegin}`]: () => json({ challenge: 'c1', options: { publicKey: { challenge: 'AQID', allowCredentials: [{ id: 'BAU', type: 'public-key' }] } } }),
    [`POST ${URLS.signInFinish}`]: () => ((signedIn = true), json({ ok: true, csrf: 'tok-2' }, 200, { 'x-csrf-token': 'tok-2' })),
    'POST /admin/api/auth/sign-out': () => ((signedIn = false), json({ ok: true })),
  });
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
const signIn = (el) => el.shadowRoot.querySelector('li-admin-sign-in');

describe('shell sign-in', () => {
  it('a sign_in error swaps the shell to the sign-in screen, not an alert', async () => {
    const el = await mount();
    expect(signIn(el)).not.toBeNull();
    expect(el.shadowRoot.querySelector('.shell')).toBeNull();
    expect(signIn(el).shadowRoot.querySelectorAll('li-button').length).toBe(1);
  });

  it('happy path: discoverable assertion, fresh CSRF, shell returns', async () => {
    const el = await mount();
    btn(signIn(el).shadowRoot, 'Sign in with a passkey').click();
    await wait();
    expect(get).toHaveBeenCalledTimes(1);
    expect(get.mock.calls[0][0].publicKey.allowCredentials).toEqual([]);
    const fin = s.calls.find((c) => c.url === URLS.signInFinish);
    expect(fin.body).toMatchObject({ challenge: 'c1', credential: { rawId: 'AQ', response: { userHandle: 'BQ' } } });
    expect(signIn(el)).toBeNull();
    expect(el.shadowRoot.querySelector('.product').textContent).toBe('Nocturne');
    await el.api.post('/admin/api/nav-x', {}).catch(() => {});
    expect(s.calls.at(-1).headers.get('x-csrf-token')).toBe('tok-2');
  });

  it('a cancelled prompt changes nothing and says so in plain words', async () => {
    get.mockRejectedValueOnce(Object.assign(new Error('x'), { name: 'NotAllowedError' }));
    const el = await mount();
    btn(signIn(el).shadowRoot, 'Sign in with a passkey').click();
    await wait();
    expect(s.calls.some((c) => c.url === URLS.signInFinish)).toBe(false);
    expect(signIn(el).shadowRoot.querySelector('.err').textContent).toBe(ERRORS.NotAllowedError);
    expect(btn(signIn(el).shadowRoot, 'Sign in with a passkey').hasAttribute('disabled')).toBe(false);
  });

  it('an unsupported browser gets a plain message and a disabled button', async () => {
    vi.stubGlobal('PublicKeyCredential', undefined);
    const el = await mount();
    expect(signIn(el).shadowRoot.querySelector('.err').textContent).toBe(ERRORS.unsupported);
    expect(btn(signIn(el).shadowRoot, 'Sign in with a passkey').hasAttribute('disabled')).toBe(true);
  });

  it('the header Sign out control posts the route with CSRF and shows sign-in', async () => {
    const el = await mount();
    btn(signIn(el).shadowRoot, 'Sign in with a passkey').click();
    await wait();
    const out = btn(el.shadowRoot.querySelector('header.top'), 'Sign out');
    expect(out.shadowRoot.querySelector('button').tabIndex).toBe(0); // keyboard reachable
    out.click();
    await wait();
    const call = s.calls.find((c) => c.url === '/admin/api/auth/sign-out');
    expect(call.headers.get('x-csrf-token')).toBe('tok-2');
    expect(signIn(el)).not.toBeNull();
    expect(el.shadowRoot.querySelector('.shell')).toBeNull();
  });
});
