import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, change, mount, q, qa, type } from './helpers.js';
import { NOW, LINKS } from './mock.js';
import { when } from '../src/api.js';

afterEach(() => (cleanup(), vi.unstubAllGlobals()));
const posts = (s) => s.calls.filter((c) => c.method === 'POST');

describe('li-admin-curtain', () => {
  it('shows the switch state and the links by group (a1 active, b2 within 48 h), labels as text', async () => {
    const { el } = await mount();
    expect(q(el, '[data-state]').dataset.state).toBe('off');
    expect(q(el, '[data-state]').textContent).toMatch(/public/i);
    const rows = qa(el, '[data-link]');
    expect(rows.map((r) => r.dataset.link)).toEqual(['a1', 'b2']);
    expect(rows[1].querySelector('.label').textContent).toBe('<b>Label</b>');
    expect(q(el, 'b')).toBeNull();
    expect(rows[0].textContent).toMatch(/expires in 5 days/);
    expect(rows[0].textContent).toMatch(/2 uses/);
  });

  it('turning on asks first, then posts the switch with the CSRF header', async () => {
    const { el, s } = await mount();
    await act(el, 'flip');
    expect(posts(s)).toEqual([]);
    expect(q(el, '[role=group]').textContent).toMatch(/teaser/);
    await act(el, 'cancel');
    expect(posts(s)).toEqual([]);
    await act(el, 'flip');
    await act(el, 'confirm');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/curtain/admin/switch', { on: true }]]);
    expect(posts(s)[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-state]').dataset.state).toBe('on');
  });

  it('turning off posts on: false', async () => {
    const { el, s } = await mount({ on: true });
    expect(q(el, '[data-state]').textContent).toMatch(/teaser/);
    await act(el, 'flip');
    await act(el, 'confirm');
    expect(posts(s).map((c) => c.body)).toEqual([{ on: false }]);
    expect(q(el, '[data-state]').dataset.state).toBe('off');
  });

  it('creates a link with label + span, shows the full URL once and copies it', async () => {
    const writeText = vi.fn(async () => {});
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    const { el, s } = await mount();
    await type(el, 'label', 'Venue');
    await change(q(el, 'li-segmented[data-field="span"]'), { value: '720' });
    await act(el, 'mint');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/curtain/admin/links', { label: 'Venue', hours: 720 }]]);
    expect(q(el, '[data-new] code').textContent).toBe('https://nocturne.test/p/curtain/enter/tok123');
    expect(q(el, '[data-link="c3"]')).not.toBeNull();
    await act(el, 'copy');
    expect(writeText).toHaveBeenCalledWith('https://nocturne.test/p/curtain/enter/tok123');
    expect(q(el, '[data-new]').textContent).toMatch(/Copied/);
    await act(el, 'done');
    expect(q(el, '[data-new]')).toBeNull();
  });

  it('an empty label mints nothing', async () => {
    const { el, s } = await mount();
    await act(el, 'mint');
    expect(posts(s)).toEqual([]);
    expect(q(el, '[role=status]').textContent).toMatch(/name/i);
  });

  it('revoke asks first, then marks the row revoked', async () => {
    const { el, s } = await mount();
    await act(el, 'revoke', '[data-link="a1"]');
    expect(posts(s)).toEqual([]);
    await act(el, 'confirm', '[data-link="a1"]');
    expect(posts(s).map((c) => c.url)).toEqual(['/p/curtain/admin/links/a1/revoke']);
    expect(q(el, '[data-link="a1"]').textContent).toMatch(/revoked/);
    expect(q(el, '[data-link="a1"] li-button[data-act="revoke"]')).toBeNull();
  });

  it('403 shows No access; a failed switch says why', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-mode="denied"]').textContent).toMatch(/No access/);
    cleanup();
    const b = await mount({ fail: 500 });
    await act(b.el, 'flip');
    await act(b.el, 'confirm');
    expect(q(b.el, '[data-state]').dataset.state).toBe('off');
    expect(q(b.el, '.err').textContent).not.toBe('');
  });

  it('when reads in plain words', () => {
    expect(when({ ...LINKS[1], revoked_at: null }, NOW)).toBe('expires in 3 h');
    expect(when({ ...LINKS[0], revoked_at: 1 }, NOW)).toBe('revoked');
    expect(when({ ...LINKS[0], expires_at: NOW - 1 }, NOW)).toBe('expired');
  });
});
