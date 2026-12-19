// HEARTH-01b site addresses: owner-only (hidden on a 403), "Add this address" needs a
// step-up (shell prompt, one retry) and shows the server's add link ON the new address
// with its QR; quick-tunnel and malformed addresses show the server's reason.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { buttons, click, confirmStepUp, mount, screen } from './helpers.js';
import { REASONS } from '../src/account.js';

afterEach(() => (cleanup(), vi.unstubAllGlobals(), localStorage.clear(), sessionStorage.clear()));
const type = (root, text) => {
  const input = root.querySelector('li-input');
  input.value = text;
  input.shadowRoot.querySelector('input').dispatchEvent(new Event('input', { bubbles: true, composed: true }));
};
const owner = (s) => (s.owner = true);

describe('li-account-origins', () => {
  it('shows nothing to a non-owner', async () => {
    const { el } = await mount();
    expect(screen(el, 'origins').querySelector('section')).toBeNull();
  });

  it('lists addresses with the primary marked, kit controls only', async () => {
    const { el } = await mount(owner);
    const root = screen(el, 'origins');
    const rows = [...root.querySelectorAll('ul[aria-label="Addresses passkeys work on"] li')];
    expect(rows.map((r) => r.textContent)).toEqual(['http://localhost:8080Primary']);
    expect(root.querySelector('select, input, button')).toBeNull();
  });

  it('add: step-up prompt, retry once, link ON the new address with a native QR', async () => {
    const { el, s } = await mount(owner);
    s.stepped = false;
    const root = screen(el, 'origins');
    type(root, 'https://nocturne.example/');
    await click(buttons(root, /^Add this address$/)[0]);
    expect(s.prompt.open).toBe(true);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(root.querySelector('[role=status]')?.textContent).toMatch(/Added https:\/\/nocturne\.example\./));
    const posts = s.calls.filter((c) => c.method === 'POST' && c.url === '/admin/api/origins');
    expect(posts).toHaveLength(2);
    expect(posts[1].body).toEqual({ origin: 'https://nocturne.example' });
    expect(posts[1].headers.get('x-csrf-token')).toBe('tok-1');
    const add = root.querySelector('li-account-add-device').shadowRoot;
    expect(add.querySelector('code').textContent).toBe('https://nocturne.example/admin/add-device#origin-token');
    expect(add.querySelector('.qr svg').getAttribute('viewBox')).toBe('0 0 29 29');
    expect(add.querySelector('script')).toBeNull();
    expect(root.querySelectorAll('ul li')).toHaveLength(2);
  });

  it('quick tunnel and malformed addresses show the server reason, nothing added', async () => {
    const { el, s } = await mount(owner);
    const root = screen(el, 'origins');
    for (const [o, code] of [['https://odd-words.trycloudflare.com', 'ephemeral_origin'], ['nocturne.example', 'bad_origin']]) {
      type(root, o);
      await click(buttons(root, /^Add this address$/)[0]);
      await vi.waitFor(() => expect(root.querySelector('[role=alert]')?.textContent).toBe(REASONS[code]));
    }
    expect(s.calls.filter((c) => c.method === 'POST')).toHaveLength(1); // the tunnel never left the page
    expect(s.origins).toEqual(['http://localhost:8080']);
    expect(root.querySelector('li-account-add-device')).toBeNull();
  });
});
