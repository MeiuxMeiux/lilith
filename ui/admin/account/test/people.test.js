import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { buttons, click, confirmStepUp, mount, screen, wait } from './helpers.js';
import { assignable, reason } from '../src/account.js';
import { ApiError } from '../../shell/src/api.js';
import { readFileSync } from 'node:fs';

afterEach(() => (cleanup(), vi.unstubAllGlobals()));

describe('sessions', () => {
  it('lists sessions, marks this browser, revokes one', async () => {
    const { el, s } = await mount();
    const root = screen(el, 'sessions');
    expect(root.textContent).toMatch(/Firefox on Linux \(this browser\)/);
    await click(buttons(root, /^Sign out Phone$/)[0]);
    await vi.waitFor(() => expect(root.querySelector('[role=status]')?.textContent).toBe('Signed out "Phone".'));
    expect(s.sessions.map((x) => x.id)).toEqual(['s1']);
    expect(root.textContent).not.toMatch(/Phone\b.*last seen/);
  });
});

describe('roles', () => {
  it('assignable: within own permissions, never owner', () => {
    const roles = [{ name: 'owner', perms: ['a', 'b'] }, { name: 'x', perms: ['a'] }, { name: 'y', perms: ['b'] }];
    expect(assignable(roles, { role: 'admin', perms: ['a'] }).map((r) => r.name)).toEqual(['x']);
    expect(assignable(roles, { role: 'owner', perms: [] }).map((r) => r.name)).toEqual(['x', 'y']);
  });

  it('pickers only for people the actor may change; keyboard assigns a role', async () => {
    const { el, s } = await mount();
    const root = screen(el, 'roles');
    const sels = [...root.querySelectorAll('li-select')];
    expect(sels.map((x) => x.dataset.user)).toEqual(['u2']); // not self, not the owner
    const box = sels[0].shadowRoot.querySelector('[role=combobox]');
    expect(box.getAttribute('aria-labelledby')).toBeTruthy();
    box.focus();
    await key(box, 'ArrowDown');
    expect(box.getAttribute('aria-expanded')).toBe('true');
    await key(box, 'End');
    await key(box, 'Enter');
    await wait();
    await vi.waitFor(() => expect(s.users[1].role).toBe('member'));
    expect(s.calls.find((c) => c.method === 'PUT').body).toEqual({ role: 'member' });
  });
});

describe('remove a helper', () => {
  it('offers Remove only for others who are not owners; confirm, passkey, then gone', async () => {
    const { el, s } = await mount((s) => (s.stepped = false));
    const root = screen(el, 'roles');
    expect(buttons(root, /^Remove /).map((b) => b.textContent.trim())).toEqual(['Remove Bo']);
    await click(buttons(root, /^Remove Bo$/)[0]);
    expect(s.calls.some((c) => c.method === 'DELETE')).toBe(false);
    expect(root.textContent).toMatch(/Bo loses access at once/);
    await click(buttons(root, /^Remove Bo now$/)[0]);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(root.querySelector('[role=status]')?.textContent).toBe('Bo was removed and signed out.'));
    expect(s.users.map((u) => u.id)).toEqual(['u1', 'u3']);
    expect(s.calls.filter((c) => c.method === 'DELETE').at(-1).url).toBe('/admin/api/users/u2');
    expect(buttons(root, /^Remove /)).toHaveLength(0);
  });

  it('is not offered without users.manage', async () => {
    const { el } = await mount((s) => (s.me = { id: 'u1', role: 'editor', perms: ['content.edit'] }));
    expect(buttons(screen(el, 'roles'), /^Remove /)).toHaveLength(0);
    expect(reason(new ApiError('http', 'x', 404), 'removeUser')).toMatch(/already removed/);
  });
});

describe('reasons', () => {
  it('maps the server status per action, falls back to the message', () => {
    expect(reason(new ApiError('http', 'Request failed (409).', 409), 'remove')).toMatch(/only passkey/);
    expect(reason(new ApiError('http', 'Request failed (400).', 400), 'label')).toMatch(/1 to 64/);
    expect(reason(new ApiError('step_up_cancelled', 'cancelled', 401), 'remove')).toBe('cancelled');
  });

  it('works at 360 px: rows wrap, no fixed widths in the CSS', () => {
    const css = readFileSync('components/account.css', 'utf8');
    expect(css).toMatch(/flex-wrap: wrap/);
    expect(css).not.toMatch(/(?<!max-|min-)width:\s*\d{3,}px/);
  });
});
