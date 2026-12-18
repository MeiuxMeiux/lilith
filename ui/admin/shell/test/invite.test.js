// OH-39 invite page: /admin/invite#<token>. The token comes from the fragment only (wiped
// from the address bar, sent only in the begin POST body); name + passkey, then the finish
// signs in and the shell opens. Refusals read in plain words. Fixture product "Nocturne".
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { modeFor } from '../src/auth.js';
import { INVITE_ERRORS, INVITE_URLS } from '../src/invite.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { json, server } from './mock.js';

const TOKEN = '7a'.repeat(32);
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };
const buf = (b) => new Uint8Array(b).buffer;
const attestation = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { attestationObject: buf([2]), clientDataJSON: buf([3]) } });
const options = { publicKey: { challenge: 'AQID', rp: { name: 'Nocturne' }, user: { id: 'BAU', name: 'co', displayName: 'Nocturne Co' }, pubKeyCredParams: [] } };
const btn = (root, text) => [...root.querySelectorAll('li-button')].find((b) => b.textContent.trim() === text);
const page = (el) => el.shadowRoot.querySelector('li-admin-redeem')?.shadowRoot;
let s, create;

beforeEach(() => {
  create = vi.fn(async () => attestation());
  vi.stubGlobal('PublicKeyCredential', class {});
  vi.stubGlobal('navigator', { ...navigator, credentials: { create, get: vi.fn() } });
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount(path, begin = () => json({ challenge: 'c9', options })) {
  history.replaceState(null, '', path);
  s = server({
    [`POST ${INVITE_URLS.begin}`]: begin,
    [`POST ${INVITE_URLS.finish}`]: () => json({ ok: true, csrf: 'tok-5' }, 200, { 'x-csrf-token': 'tok-5' }),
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

describe('invite page', () => {
  it('is its own public mode', () => {
    expect(modeFor('/admin/invite')).toBe('invite');
  });

  it('token from the fragment only, name + passkey, then signed in to the shell', async () => {
    const el = await mount(`/admin/invite#${TOKEN}`);
    expect(location.href).not.toContain(TOKEN);
    expect(s.calls).toHaveLength(0); // no nav fetch, no session probe
    expect(page(el).querySelector('h1').textContent).toBe('Accept your invite');
    expect(btn(page(el), 'Create passkey').hasAttribute('disabled')).toBe(true);
    await type(page(el), 'Your name', 'Nocturne Co');
    await press(page(el), 'Create passkey');
    expect(create).toHaveBeenCalledTimes(1);
    expect(s.calls.slice(0, 2).map((c) => c.url)).toEqual([INVITE_URLS.begin, INVITE_URLS.finish]);
    expect(s.calls[0].body).toEqual({ token: TOKEN, name: 'Nocturne Co' });
    expect(s.calls[1].body).toMatchObject({ challenge: 'c9', credential: { rawId: 'AQ' } });
    for (const c of s.calls) expect(c.url).not.toContain(TOKEN);
    expect(page(el)).toBeUndefined();
    expect(location.pathname).toBe('/admin/');
    expect(el.shadowRoot.querySelector('.product').textContent).toBe('Nocturne');
  });

  it('a missing token explains what to do and cannot start', async () => {
    const el = await mount('/admin/invite');
    expect(page(el).querySelector('.err').textContent).toBe(INVITE_ERRORS.no_invite);
    expect(btn(page(el), 'Create passkey').hasAttribute('disabled')).toBe(true);
  });

  for (const [status, why] of [[404, 'invite_unknown'], [409, 'invite_used'], [410, 'invite_expired'], [403, 'invite_refused']]) {
    it(`${status} reads as ${why}, no passkey prompt`, async () => {
      const el = await mount(`/admin/invite#${TOKEN}`, () => json({ error: why }, status));
      await type(page(el), 'Your name', 'Nocturne Co');
      await press(page(el), 'Create passkey');
      expect(create).not.toHaveBeenCalled();
      expect(page(el).querySelector('.err').textContent).toBe(INVITE_ERRORS[why]);
    });
  }
});
