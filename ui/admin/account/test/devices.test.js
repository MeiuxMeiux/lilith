import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { buttons, click, confirmStepUp, mount, screen } from './helpers.js';
import { REASONS } from '../src/account.js';

afterEach(() => (cleanup(), vi.unstubAllGlobals(), localStorage.clear(), sessionStorage.clear()));
const routes = (s) => s.calls.map((c) => `${c.method} ${c.url}`);

describe('li-account-devices', () => {
  it('lists passkeys with named actions', async () => {
    const { el } = await mount();
    const root = screen(el, 'devices');
    expect(root.querySelector('ul[aria-label="Your passkeys"] li').textContent).toMatch(/Nocturne laptop/);
    expect(buttons(root, /^Remove Nocturne laptop$/)).toHaveLength(1);
    expect(root.querySelector('section').getAttribute('aria-labelledby')).toBe('h');
  });

  it('last-passkey removal shows the server reason', async () => {
    const { el, s } = await mount();
    const root = screen(el, 'devices');
    await click(buttons(root, /^Remove/)[0]);
    await vi.waitFor(() => expect(root.querySelector('[role=alert]')?.textContent).toBe(REASONS.last_passkey));
    expect(s.devices).toHaveLength(1);
    expect(s.calls.find((c) => c.method === 'DELETE').headers.get('x-csrf-token')).toBe('tok-1');
  });

  it('remove with a step-up hint opens the shell prompt, then retries once', async () => {
    const { el, s } = await mount((s) => s.devices.push({ id: 'd2', label: 'Spare key', created_at: '2026-11-02T00:00:00Z' }));
    s.stepped = false;
    const fresh = screen(el, 'devices');
    expect(buttons(fresh, /^Remove Spare key$/)).toHaveLength(1);
    await click(buttons(fresh, /^Remove Spare key$/)[0]);
    expect(s.prompt.open).toBe(true);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(fresh.querySelector('[role=status]')?.textContent).toMatch(/Removed "Spare key"/));
    expect(routes(s).filter((r) => r === 'DELETE /admin/api/account/devices/d2')).toHaveLength(2);
    expect(s.devices.map((d) => d.id)).toEqual(['d1']);
  });

  it('add on this device: step-up prompt, then the WebAuthn registration', async () => {
    const { el, s } = await mount();
    s.stepped = false;
    const buf = (b) => new Uint8Array(b).buffer;
    const create = vi.fn(async () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { attestationObject: buf([2]), clientDataJSON: buf([3]) } }));
    vi.stubGlobal('navigator', { ...navigator, credentials: { create } });
    const root = screen(el, 'devices');
    const input = root.querySelector('li-input');
    input.value = 'Desk key';
    input.shadowRoot.querySelector('input').dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await click(buttons(root, /Add passkey on this device/)[0]);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(root.querySelector('[role=status]')?.textContent).toBe('Passkey added.'));
    expect(create).toHaveBeenCalledTimes(1);
    const fin = s.calls.find((c) => c.url.endsWith('/add/finish'));
    expect(fin.body).toMatchObject({ ceremony: 'c9', credential: { rawId: 'AQ', response: { attestationObject: 'Ag' } } });
    expect(root.textContent).toMatch(/Desk key|Passkey/);
  });

  it('rename saves the trimmed label', async () => {
    const { el, s } = await mount();
    const root = screen(el, 'devices');
    await click(buttons(root, /^Rename/)[0]);
    const input = root.querySelector('form.grow li-input');
    input.value = '  Main laptop ';
    input.shadowRoot.querySelector('input').dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await click(buttons(root, /^Save$/)[0]);
    await vi.waitFor(() => expect(s.devices[0].label).toBe('Main laptop'));
  });
});
