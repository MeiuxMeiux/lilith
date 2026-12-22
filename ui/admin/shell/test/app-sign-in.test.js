// LILITH-R3-17 app sign-in page: /admin/app-sign-in#<request>. The request token comes from
// the fragment only (wiped, sent only in the approve body); one passkey assertion approves;
// the page follows the link the server names and signs nobody in here. Product "Nocturne".
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { ERRORS, URLS, modeFor } from '../src/auth.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { json, server } from './mock.js';

const REQUEST = '5c'.repeat(32);
const LINK = `lilith-app://sign-in?code=${'9d'.repeat(32)}`;
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };
const buf = (b) => new Uint8Array(b).buffer;
const assertion = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { authenticatorData: buf([2]), clientDataJSON: buf([3]), signature: buf([4]), userHandle: buf([5]) } });
const page = (el) => el.shadowRoot.querySelector('li-admin-sign-in').shadowRoot;
const button = (el) => page(el).querySelector('li-button');
let s, get;

beforeEach(() => {
  get = vi.fn(async () => assertion());
  vi.stubGlobal('PublicKeyCredential', class {});
  vi.stubGlobal('navigator', { ...navigator, credentials: { create: vi.fn(), get } });
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount(path, approve = () => json({ redirect: LINK })) {
  history.replaceState(null, '', path);
  s = server({
    [`POST ${URLS.signInBegin}`]: () => json({ challenge: 'c7', options: { publicKey: { challenge: 'AQID' } } }),
    [`POST ${URLS.appApprove}`]: approve,
  });
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
const press = async (el) => (button(el).shadowRoot.querySelector('button').click(), await wait());

describe('app sign-in page', () => {
  it('is its own public mode', () => {
    expect(modeFor('/admin/app-sign-in')).toBe('handoff');
  });

  it('says what it is for, waits for a tap, then approves with one assertion', async () => {
    const el = await mount(`/admin/app-sign-in#${REQUEST}`);
    expect(location.href).not.toContain(REQUEST);
    expect(s.calls).toHaveLength(0); // no nav fetch, nothing approved by opening the page
    expect(page(el).querySelector('h1').textContent).toBe('Sign in to the app');
    expect(button(el).textContent.trim()).toBe('Approve with a passkey');
    await press(el);
    expect(s.calls.map((c) => c.url)).toEqual([URLS.signInBegin, URLS.appApprove]);
    expect(s.calls[1].body).toMatchObject({ request: REQUEST, challenge: 'c7' });
    expect(page(el).querySelector('[role="status"]').textContent).toContain('Go back to the app');
    expect([...page(el).querySelectorAll('a')].map((a) => a.getAttribute('href'))).toContain(LINK);
    expect(button(el)).toBeNull();
  });

  it('a spent or missing request reads in plain words and sends nothing more', async () => {
    let el = await mount(`/admin/app-sign-in#${REQUEST}`, () => json({ error: 'bad_request_token' }, 410));
    await press(el);
    expect(page(el).querySelector('[role="alert"]').textContent).toBe(ERRORS.app_link_dead);
    cleanup();
    el = await mount('/admin/app-sign-in');
    expect(page(el).querySelector('[role="alert"]').textContent).toBe(ERRORS.app_link_dead);
    await press(el);
    expect(s.calls).toHaveLength(0);
    expect(get).toHaveBeenCalledTimes(1);
  });
});
