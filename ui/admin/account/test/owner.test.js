import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { buttons, click, confirmStepUp, mount, screen, wait } from './helpers.js';
import { DAY } from '../src/account.js';
import { ownerReason, ownersFirst } from '../src/owner.js';
import { ApiError } from '../../shell/src/api.js';

afterEach(() => (cleanup(), vi.unstubAllGlobals()));

const OWNER_PERMS = ['users.manage', 'users.invite', 'content.edit', 'billing.manage'];
const asOwner = (s) => {
  s.me = { id: 'u1', role: 'owner', perms: OWNER_PERMS };
  s.users = [{ id: 'u2', name: 'Bo', role: 'editor' }, { id: 'u1', name: 'Ada', role: 'owner' }, { id: 'u3', name: 'Cy', role: 'owner' }];
};
const pick = async (root, field, value) => {
  root.querySelector(`li-select[data-field=${field}]`).dispatchEvent(new CustomEvent('change', { detail: { value }, bubbles: true }));
  await wait();
};
const options = (root) => [...root.querySelectorAll('li-select[data-field=role] li-option')].map((o) => o.getAttribute('value'));

describe('owner invite', () => {
  it('is not offered to a non-owner, and no removal is read', async () => {
    const { el, s } = await mount();
    expect(options(screen(el, 'invites'))).not.toContain('owner');
    expect(s.calls.some((c) => /owner-removal/.test(c.url))).toBe(false);
    expect(screen(el, 'owners').textContent).not.toMatch(/owner/i);
  });

  it('warns, asks for a passkey, shows the link once with Copy, then drops it', async () => {
    const { el, s } = await mount((s) => (asOwner(s), (s.stepped = false)));
    const root = screen(el, 'invites');
    expect(options(root)[0]).toBe('owner');
    await pick(root, 'role', 'owner');
    expect(root.querySelector('[data-warn]').textContent).toMatch(/everything you can/);
    expect(root.querySelector('li-select[data-field=ttl]')).toBeNull();
    await click(buttons(root, /Create invite link/)[0]);
    await confirmStepUp(s);
    await vi.waitFor(() => expect(root.querySelector('[data-secret]')?.textContent).toMatch(/invite-owner-tok$/));
    const posts = s.calls.filter((c) => c.method === 'POST' && /invites/.test(c.url));
    expect(posts.at(-1).body).toEqual({ role: 'owner', ttl_ms: DAY });
    expect(buttons(root, /Copy link/)).toHaveLength(1);
    await click(buttons(root, /^Done$/)[0]);
    expect(root.querySelector('[data-secret]')).toBeNull();
  });
});

describe('owners', () => {
  it('lists owners first', async () => {
    const { el } = await mount(asOwner);
    const names = [...screen(el, 'roles').querySelectorAll('li.row .grow')].map((x) => x.firstChild.textContent);
    expect(names).toEqual(['Ada', 'Cy', 'Bo']);
    expect(ownersFirst([{ role: 'x' }, { role: 'owner' }]).map((u) => u.role)).toEqual(['owner', 'x']);
  });

  it('shows a pending removal of me with Cancel', async () => {
    const { el, s } = await mount((s) => (asOwner(s), (s.removals.u1 = { id: 'r1', by: 'u3', to_role: 'admin', due_ms: 9e12 })));
    const root = screen(el, 'owners');
    expect(root.querySelector('[role=alert][data-removal=u1]').textContent).toMatch(/Cy started removing you as owner/);
    await click(buttons(root, /^Cancel removal$/)[0]);
    await vi.waitFor(() => expect(s.calls.some((c) => c.method === 'DELETE' && /u1\/owner-removal/.test(c.url))).toBe(true));
    await vi.waitFor(() => expect(root.querySelector('[data-removal]')).toBeNull());
  });

  it('starts removing another owner after a confirm, then shows it pending', async () => {
    const { el, s } = await mount(asOwner);
    const root = screen(el, 'owners');
    expect(buttons(root, /Remove Ada/)).toHaveLength(0);
    await click(buttons(root, /^Remove Cy as owner$/)[0]);
    expect(s.calls.some((c) => c.method === 'POST')).toBe(false);
    await click(buttons(root, /^Start the 24 hour notice$/)[0]);
    await vi.waitFor(() => expect(s.removals.u3?.to_role).toBe('admin'));
    await vi.waitFor(() => expect(root.querySelector('[data-removal=u3]')?.textContent).toMatch(/Cy stops being an owner/));
    expect(buttons(root, /^Cancel removal$/)).toHaveLength(1);
  });

  it('maps owner refusals to plain words', () => {
    expect(ownerReason(new ApiError('http', 'x', 429), 'invite')).toMatch(/3 owner invites a day/);
    expect(ownerReason(new ApiError('http', 'x', 403), 'invite')).toMatch(/Only an owner/);
  });
});
