import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { MESSAGES } from '../src/api.js';
import { load } from '../src/panels.js';
import { cleanup, key, settle } from '../../../kit/test/helpers.js';
import { definePanel, json, server, stepUpRequired } from './mock.js';

let s;
beforeAll(() => load('li-skin-builder')); // its lazy chunk, so mounts below are synchronous
const wait = async (n = 6) => { for (let i = 0; i < n; i++) await settle(); };
beforeEach(() => {
  localStorage.clear();
  definePanel('li-nocturne-events');
  definePanel('li-nocturne-guests');
  history.replaceState(null, '', '#');
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount(routes) {
  s = server(routes);
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  el.setAttribute('csrf', 'tok-1');
  document.body.append(el);
  await wait();
  return el;
}
const sr = (el, q) => el.shadowRoot.querySelector(q);
const nav = (el) => sr(el, 'li-admin-nav').shadowRoot;
const links = (el) => [...nav(el).querySelectorAll('a .label')].filter((a) => !a.closest('[hidden]')).map((a) => a.textContent.trim());
const panelTag = (el) => sr(el, 'li-admin-panel')?.shadowRoot.querySelector('.mount')?.firstElementChild?.localName;

describe('li-admin-shell', () => {
  it('builds nav from the runtime fixture and mounts the skin builder as a panel', async () => {
    const el = await mount();
    expect(sr(el, '.product').textContent).toBe('Nocturne');
    expect(links(el)).toEqual(['Skins', 'Events']);
    expect(panelTag(el)).toBe('li-skin-builder');
    expect(nav(el).querySelector('[aria-current="page"] .label').textContent).toBe('Skins');
    expect(sr(el, 'nav, li-admin-nav')).not.toBeNull();
    expect(nav(el).querySelector('nav').getAttribute('aria-label')).toBe('Admin');
  });

  it('a panel appears and disappears when its enabled flag flips, with no rebuild', async () => {
    const el = await mount();
    s.nav.panels[2].enabled = true;
    document.dispatchEvent(new Event('li-nav-changed'));
    await wait();
    expect(links(el)).toEqual(['Skins', 'Events', 'Guest list']);
    nav(el).querySelector('[data-id="guestlist"]').click();
    await wait();
    expect(panelTag(el)).toBe('li-nocturne-guests');
    s.nav.panels[2].enabled = false;
    await el.refresh();
    await wait();
    expect(links(el)).toEqual(['Skins', 'Events']);
    expect(panelTag(el)).toBe('li-skin-builder'); // fell back to the first panel
  });

  it('nav keyboard: arrows move focus over group heads and links and wrap', async () => {
    const el = await mount();
    const items = [...nav(el).querySelectorAll('[data-nav]')];
    expect(items.map((x) => x.textContent.trim())).toEqual(['Appearance', 'Skins', 'Plugins', 'Events']);
    items[0].focus();
    await key(items[0], 'ArrowDown');
    expect(nav(el).activeElement).toBe(items[1]);
    await key(items[1], 'End');
    expect(nav(el).activeElement).toBe(items[3]);
    await key(items[3], 'ArrowDown');
    expect(nav(el).activeElement).toBe(items[0]);
    await key(items[0], 'ArrowUp');
    expect(nav(el).activeElement).toBe(items[3]);
  });

  it('command palette: Ctrl+K opens, typing filters, Enter navigates', async () => {
    const el = await mount();
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }));
    await wait();
    const pal = sr(el, 'li-command-palette');
    const field = pal.shadowRoot.querySelector('[role=combobox]');
    expect(field.getAttribute('aria-label')).toBe('Admin commands');
    field.value = 'events';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    await wait();
    await key(field, 'Enter');
    await wait();
    expect(panelTag(el)).toBe('li-nocturne-events');
    expect(location.hash).toBe('#/p/events');
  });

  it('401 step-up hint opens the prompt, asserts a passkey, and retries once', async () => {
    let n = 0;
    const el = await mount({
      'POST /admin/api/keys': () => (n++ ? json({ saved: true }) : stepUpRequired()),
      'POST /admin/api/auth/step-up/begin': () => json({ challenge: 'c1', options: { publicKey: { challenge: 'AQID', allowCredentials: [{ id: 'BAU', type: 'public-key' }] } } }),
      'POST /admin/api/auth/step-up/finish': () => json({ ok: true }),
    });
    const buf = (b) => new Uint8Array(b).buffer;
    const get = vi.fn(async () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { authenticatorData: buf([2]), clientDataJSON: buf([3]), signature: buf([4]), userHandle: null } }));
    vi.stubGlobal('navigator', { ...navigator, credentials: { get } });
    const done = el.api.post('/admin/api/keys', { label: 'x' });
    await wait();
    const prompt = document.body.querySelector('li-step-up');
    expect(prompt.open).toBe(true);
    const confirm = [...prompt.shadowRoot.querySelectorAll('li-button')].find((b) => /passkey/.test(b.textContent));
    confirm.click();
    expect(await done).toEqual({ saved: true });
    expect(get).toHaveBeenCalledTimes(1);
    expect(s.calls.map((c) => `${c.method} ${c.url}`).slice(1)).toEqual([
      'POST /admin/api/keys', 'POST /admin/api/auth/step-up/begin', 'POST /admin/api/auth/step-up/finish', 'POST /admin/api/keys',
    ]);
    expect(s.calls.slice(1).every((c) => c.headers.get('x-csrf-token') === 'tok-1')).toBe(true);
    expect(s.calls[3].body).toMatchObject({ challenge: 'c1', credential: { rawId: 'AQ' } });
    await wait();
    expect(prompt.open).toBe(false);
  });

  it('cancelling step-up rejects without retry and says why', async () => {
    const el = await mount({ 'POST /admin/api/keys': stepUpRequired });
    const done = el.api.post('/admin/api/keys', {});
    await wait();
    const prompt = document.body.querySelector('li-step-up');
    [...prompt.shadowRoot.querySelectorAll('li-button')].find((b) => b.textContent.trim() === 'Cancel').click();
    await expect(done).rejects.toMatchObject({ kind: 'step_up_cancelled' });
    expect(s.calls.filter((c) => c.url === '/admin/api/keys').length).toBe(1);
  });

  it('403 CSRF shows a clear error in the shell', async () => {
    const el = await mount({ 'POST /admin/api/x': () => json({ error: 'csrf' }, 403) });
    await expect(el.api.post('/admin/api/x', {})).rejects.toMatchObject({ kind: 'csrf' });
    await wait();
    expect(sr(el, '.alert[role=alert]').textContent).toBe(MESSAGES.csrf);
  });
});
