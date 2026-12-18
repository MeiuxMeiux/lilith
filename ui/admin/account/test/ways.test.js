// li-account-ways (health meter + passphrase card) and li-account-pass-switch (owner only).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { buttons, click, confirmStepUp, mount, screen, wait } from './helpers.js';
import { REASONS } from '../src/account.js';

afterEach(() => (cleanup(), vi.unstubAllGlobals(), localStorage.clear(), sessionStorage.clear()));
const routes = (s) => s.calls.map((c) => `${c.method} ${c.url}`);
const type = (root, text) => {
  const input = root.querySelector('li-input');
  input.value = text;
  input.shadowRoot.querySelector('input').dispatchEvent(new Event('input', { bubbles: true, composed: true }));
};
const status = (root) => root.querySelector('[role=status]')?.textContent;
const alert = (root) => root.querySelector('[role=alert]')?.textContent;
const PHRASE = 'nocturne night garden';

describe('li-account-ways', () => {
  it('meter carries the server health as aria-valuenow, fill set through CSSOM', async () => {
    const { el } = await mount();
    const root = screen(el, 'ways');
    const m = root.querySelector('[role=meter]');
    expect([m.getAttribute('aria-valuemin'), m.getAttribute('aria-valuemax'), m.getAttribute('aria-valuenow')]).toEqual(['0', '100', '70']);
    expect(m.querySelector('span').style.getPropertyValue('--fill')).toBe('70%');
    expect(root.textContent).toMatch(/1 way in: 1 passkey\./);
    expect(buttons(root, /^Set passphrase$/)).toHaveLength(1);
  });

  it('set goes through step-up and CSRF, then the card offers replace and remove', async () => {
    const { el, s } = await mount();
    s.stepped = false;
    const root = screen(el, 'ways');
    type(root, PHRASE);
    await click(buttons(root, /^Set passphrase$/)[0]);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(status(root)).toBe('Passphrase saved.'));
    expect(s.phrase).toBe(PHRASE);
    const puts = s.calls.filter((c) => c.method === 'PUT');
    expect(puts).toHaveLength(2);
    expect(puts[1].headers.get('x-csrf-token')).toBe('tok-1');
    expect(root.querySelector('li-input').value).toBe('');
    expect(root.querySelector('[role=meter]').getAttribute('aria-valuenow')).toBe('80');
    expect(buttons(root, /^Replace passphrase$/)).toHaveLength(1);
    await click(buttons(root, /^Remove passphrase$/)[0]);
    await vi.waitFor(() => expect(status(root)).toBe('Passphrase removed.'));
    expect(s.phrase).toBe(null);
  });

  it('too short is refused before any request', async () => {
    const { el, s } = await mount();
    const root = screen(el, 'ways');
    type(root, 'short');
    await click(buttons(root, /^Set passphrase$/)[0]);
    expect(alert(root)).toMatch(/at least 12 characters/);
    expect(routes(s).filter((r) => r.startsWith('PUT'))).toHaveLength(0);
  });

  it('removing the last way in shows the 409 reason and keeps the passphrase', async () => {
    const { el, s } = await mount((s) => ((s.devices = []), (s.phrase = PHRASE)));
    const root = screen(el, 'ways');
    await click(buttons(root, /^Remove passphrase$/)[0]);
    await vi.waitFor(() => expect(alert(root)).toBe(REASONS.last_way_in));
    expect(s.phrase).toBe(PHRASE);
  });

  it('switched off: a note, no form, the kept passphrase can still be removed', async () => {
    const { el } = await mount((s) => ((s.passOn = false), (s.phrase = PHRASE)));
    const root = screen(el, 'ways');
    expect(root.textContent).toMatch(/switched passphrase sign-in off\. Yours is kept, unused\./);
    expect(root.querySelector('form')).toBe(null);
    expect(buttons(root, /^Remove passphrase$/)).toHaveLength(1);
  });
});

describe('li-account-pass-switch', () => {
  it('hidden for anyone but the owner (403 on load)', async () => {
    const { el } = await mount();
    expect(screen(el, 'pass-switch').querySelector('li-switch')).toBe(null);
  });

  it('owner flips it with a PUT; the ways card follows on reload', async () => {
    const { el, s } = await mount((s) => (s.owner = true));
    const root = screen(el, 'pass-switch');
    const sw = root.querySelector('li-switch');
    expect(sw.checked).toBe(true);
    sw.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: false } }));
    await wait();
    expect(s.calls.find((c) => c.method === 'PUT').body).toEqual({ passphrase: false });
    expect(status(root)).toMatch(/off\. Saved passphrases are kept\./);
    expect(s.passOn).toBe(false);
  });
});
