import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { cards, meta } from '../src/secrets.js';
import { cleanup, key, settle } from '../../../kit/test/helpers.js';
import { PLUGINS, server } from './mock.js';

const PASTE = 'nocturne-pasted-value-QRST';
afterEach(() => (cleanup(), localStorage.clear(), sessionStorage.clear()));
const wait = async (n = 8) => { for (let i = 0; i < n; i++) await settle(); };
async function mount(s = server()) {
  const el = document.createElement('li-admin-keys');
  el.api = s.api;
  document.body.append(el);
  await wait();
  const card = (name) => [...el.shadowRoot.querySelectorAll('li-secret-card')].find((c) => c.card.name === name);
  return { s, el, card };
}
const btn = (c, label) => [...c.shadowRoot.querySelectorAll('li-button')].find((b) => b.textContent.trim() === label);
const inner = (c) => c.shadowRoot.querySelector('li-input')?.shadowRoot.querySelector('input');
/** Every serialised trace of the page: light + shadow DOM markup, input values, storage. */
function traces(root = document.body) {
  const out = [root.outerHTML ?? ''];
  const walk = (n) => {
    if (n.value !== undefined && typeof n.value === 'string') out.push(n.value);
    if (n.shadowRoot) (out.push(n.shadowRoot.innerHTML), [...n.shadowRoot.querySelectorAll('*')].forEach(walk));
  };
  [...root.querySelectorAll('*')].forEach(walk);
  for (const st of [localStorage, sessionStorage]) for (let i = 0; i < st.length; i++) out.push(st.key(i), st.getItem(st.key(i)));
  out.push(document.cookie);
  return out.join('\n');
}
async function paste(c, value) {
  const f = inner(c);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(2);
}

describe('li-admin-keys secret cards', () => {
  it('one card per declared secret (deduped, invalid names dropped), metadata whitelisted', async () => {
    expect(cards(PLUGINS, []).map((c) => [c.name, c.plugin])).toEqual([
      ['nocturne_mail_token', 'nocturne-mail'],
      ['nocturne_art_key', 'nocturne-art'],
    ]);
    expect(meta({ fingerprint: 'ab', last4: 'WXYZ', value: 'leak', key_version: 2 })).not.toHaveProperty('value');
    const { card } = await mount();
    expect(card('nocturne_mail_token').shadowRoot.querySelector('[data-summary]').textContent).toMatch(/Not set/);
    expect(card('nocturne_art_key').shadowRoot.querySelector('[data-summary]').textContent).toMatch(/ends in WXYZ/);
  });

  it('pasted value is never re-rendered after save: DOM, shadow DOM and storage are clean', async () => {
    const { s, card } = await mount();
    const c = card('nocturne_mail_token');
    const f = inner(c);
    expect(f.type).toBe('password');
    expect(f.getAttribute('autocomplete')).toBe('off');
    expect(f.hasAttribute('name') && f.getAttribute('name')).toBeFalsy();
    expect(c.closest('form') ?? c.shadowRoot.querySelector('form')).toBeNull();
    await paste(c, PASTE);
    btn(c, 'Save key').click();
    await wait();
    const put = s.calls.find((r) => r.method === 'PUT');
    expect(put.body).toBe(PASTE);
    expect(put.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(traces()).not.toContain(PASTE);
    expect(traces()).not.toContain('pasted-value');
    expect(c.shadowRoot.querySelector('[data-summary]').textContent).toMatch(/Fingerprint [0-9a-f]{8}, ends in QRST/);
    expect(c.shadowRoot.querySelector('li-input')).toBeNull();
  });

  it('a failed save still wipes the field (re-paste needed), and says why', async () => {
    const s = server();
    s.failPut = true;
    const { card } = await mount(s);
    const c = card('nocturne_mail_token');
    await paste(c, PASTE);
    btn(c, 'Save key').click();
    await wait();
    expect(inner(c).value).toBe('');
    expect(traces()).not.toContain(PASTE);
    expect(c.shadowRoot.querySelector('[role=status]').textContent).toMatch(/failed \(500\)/);
  });

  it('replace re-creates an empty field; the new value is wiped before the request', async () => {
    const { s, card } = await mount();
    const c = card('nocturne_art_key');
    btn(c, 'Replace').click();
    await wait();
    expect(inner(c).value).toBe('');
    await paste(c, 'nocturne-replacement-LMNO');
    btn(c, 'Save key').click();
    await wait();
    expect(s.stored.get('nocturne_art_key').key_version).toBe(2);
    expect(traces()).not.toContain('replacement');
  });

  it('test shows the result without the value; clear shows the cleared state', async () => {
    const { card } = await mount();
    const c = card('nocturne_art_key');
    btn(c, 'Test key').click();
    await wait();
    const status = () => c.shadowRoot.querySelector('[role=status]').textContent;
    expect(status()).toMatch(/accepted this key \(HTTP 200\)/);
    expect(status()).not.toMatch(/nocturne-art-0000/);
    btn(c, 'Clear').click();
    await wait();
    expect(c.shadowRoot.querySelector('section').dataset.state).toBe('cleared');
    expect(c.shadowRoot.querySelector('[data-summary]').textContent).toMatch(/^Cleared/);
    expect(status()).toMatch(/Cleared/);
  });

  it('keyboard + ARIA: labelled sections, native buttons reachable, field labelled', async () => {
    const { el, card } = await mount();
    expect(el.shadowRoot.querySelector('section').getAttribute('aria-labelledby')).toBe('kh');
    const c = card('nocturne_mail_token');
    expect(c.shadowRoot.querySelector('section').getAttribute('aria-labelledby')).toBe('t');
    const f = inner(c);
    expect(f.closest('.field').querySelector('label').textContent).toMatch(/Paste the key/);
    f.focus();
    await key(f, 'Tab');
    const b = btn(c, 'Save key').shadowRoot.querySelector('button');
    expect(b.tagName).toBe('BUTTON');
    expect(b.disabled).toBe(false);
  });
});
