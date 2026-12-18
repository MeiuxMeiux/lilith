// Shown-once secrets: recovery codes, invite links and add-device links appear once,
// disappear on Done, and nothing lands in web storage, cookies or IndexedDB names.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { buttons, click, confirmStepUp, mount, screen, storageEmpty } from './helpers.js';

afterEach(() => (cleanup(), vi.unstubAllGlobals(), localStorage.clear(), sessionStorage.clear()));
const secrets = (root) => [...root.querySelectorAll('[data-secret]')].map((n) => n.textContent);
const html = (el) => ['devices', 'invites', 'recovery'].map((n) => screen(el, n).innerHTML).join('');

function spyStorage() {
  const set = vi.spyOn(Storage.prototype, 'setItem');
  return () => (expect(set).not.toHaveBeenCalled(), expect(storageEmpty()).toBe(true), expect(document.cookie).toBe(''));
}

describe('shown-once secrets', () => {
  it('recovery codes: step-up, shown once, gone after "I saved them", nothing persisted', async () => {
    const clean = spyStorage();
    const { el, s } = await mount();
    s.stepped = false;
    const root = screen(el, 'recovery');
    await click(buttons(root, /Make new recovery codes/)[0]);
    expect(s.prompt.open).toBe(true);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(secrets(root)).toHaveLength(10));
    expect(secrets(root)[0]).toBe('code-0-xyzw');
    expect(root.querySelector('[role=group]').getAttribute('aria-label')).toBe('Recovery kit, shown once');
    await click(buttons(root, /I saved them/)[0]);
    expect(secrets(root)).toEqual([]);
    expect(html(el)).not.toMatch(/code-\d-xyzw/);
    expect(root.querySelector('[role=status]').textContent).toMatch(/will not be shown again/);
    clean();
  });

  it('invite link: role + expiry from the picker, copy once, gone after Done', async () => {
    const clean = spyStorage();
    const writeText = vi.fn(async () => {});
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    const { el, s } = await mount();
    const root = screen(el, 'invites');
    const opts = [...root.querySelectorAll('li-select[data-field=role] li-option')].map((o) => o.getAttribute('value'));
    expect(opts).toEqual(['admin', 'editor', 'member']); // never owner
    root.querySelector('li-select[data-field=role]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value: 'editor' } }));
    root.querySelector('li-select[data-field=ttl]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value: '3600000' } }));
    await click(buttons(root, /Create invite link/)[0]);
    await vi.waitFor(() => expect(secrets(root)).toHaveLength(1));
    expect(s.calls.find((c) => c.url === '/admin/api/invites').body).toEqual({ role: 'editor', ttl_ms: 3600000 });
    expect(secrets(root)[0]).toMatch(/\/admin\/invite#invite-editor-tok$/);
    await click(buttons(root, /Copy link/)[0]);
    expect(writeText).toHaveBeenCalledWith(expect.stringMatching(/invite-editor-tok$/));
    await click(buttons(root, /^Done$/)[0]);
    expect(html(el)).not.toMatch(/invite-editor-tok/);
    clean();
  });

  it('add-device link: step-up, shown once with its expiry, gone after Done', async () => {
    const clean = spyStorage();
    const { el, s } = await mount();
    s.stepped = false;
    const root = screen(el, 'devices');
    await click(buttons(root, /Link for another device/)[0]);
    await confirmStepUp(s);
    const add = () => root.querySelector('li-account-add-device')?.shadowRoot;
    await vi.waitFor(() => expect(secrets(add())[0]).toMatch(/\/admin\/add-device#link-token-abc$/));
    expect(secrets(root)).toEqual([]); // the token lives only inside the add-device panel
    expect(add().textContent).toMatch(/works once/);
    await click(buttons(add(), /^Done$/)[0]);
    expect(add()).toBeUndefined();
    expect(html(el)).not.toMatch(/link-token-abc/);
    clean();
  });
});
