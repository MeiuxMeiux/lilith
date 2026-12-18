import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, card, fill, form, mount, q, qa, type, wait } from './helpers.js';
import { FAR, KEY } from './mock.js';

afterEach(() => cleanup());
const posts = (s) => s.calls.filter((c) => c.method === 'POST');

describe('li-admin-licences', () => {
  it('lists keys with state, devices in use and the label as text', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-licence]').map((c) => c.dataset.state)).toEqual(['active', 'expired', 'revoked']);
    expect(card(el, 'a1').querySelector('.label').textContent).toBe('<b>Spring</b> order');
    expect(q(el, 'b')).toBeNull();
    expect(card(el, 'a1').textContent).toMatch(/1 of 2 devices in use/);
    expect(card(el, 'a1').textContent).toMatch(/Active until 2099-12-31/);
    expect(card(el, 'c3').textContent).toMatch(/Revoked on .*: refunded/);
    expect(card(el, 'c3').querySelector('[data-act="revoke"]')).toBeNull();
    expect(q(el, '[data-public]').textContent).toMatch(/ed25519:00ff/);
  });

  it('issues after a passkey, shows the key once, copies it, then drops it', async () => {
    const copied = [];
    const { el, s } = await mount({}, true, async (t) => copied.push(t));
    await fill(el);
    await act(form(el), 'issue');
    expect(s.asked).toBe(1);
    const p = posts(s);
    expect(p[1].body).toEqual({ product: 'Nocturne', plan: 'studio', seats: 3, expires: FAR, label: 'Order 9' });
    expect(p[1].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(form(el), '[data-key]').textContent).toBe(KEY);
    expect(card(el, 'new')).not.toBeNull();
    await act(form(el), 'copy');
    expect(copied).toEqual([KEY]);
    await act(form(el), 'done');
    expect(form(el)).toBeNull();
    await act(el, 'new');
    expect(q(form(el), '[data-key]')).toBeNull();
    expect(el.shadowRoot.textContent).not.toContain(KEY);
  });

  it('a blocked clipboard says to select the key and keeps it on screen', async () => {
    const { el } = await mount({ stepped: true }, true, async () => { throw new Error('no'); });
    await fill(el);
    await act(form(el), 'issue');
    await act(form(el), 'copy');
    expect(q(form(el), '.err').textContent).toMatch(/Select the key/);
    expect(q(form(el), '[data-key]').textContent).toBe(KEY);
  });

  it('checks the form before any request', async () => {
    const { el, s } = await mount({ stepped: true });
    const bad = [[{ plan: '' }, /product and a plan/], [{ seats: '0' }, /whole number/], [{ seats: '1.5' }, /whole number/], [{ until: '' }, /Pick the day/], [{ until: '2020-01-01' }, /future/]];
    for (const [v, want] of bad) {
      await fill(el, v);
      await act(form(el), 'issue');
      expect(q(form(el), '.err').textContent).toMatch(want);
      await act(form(el), 'cancel');
    }
    expect(posts(s)).toEqual([]);
  });

  it('revoke needs a second click, then sends the reason', async () => {
    const { el, s } = await mount({ stepped: true });
    await act(el, 'revoke', '[data-licence="a1"]');
    expect(posts(s)).toEqual([]);
    await act(el, 'keep', '[data-licence="a1"]');
    expect(q(el, '[data-act="confirm"]')).toBeNull();
    await act(el, 'revoke', '[data-licence="a1"]');
    await type(el, 'reason', ' refunded ');
    await act(el, 'confirm', '[data-licence="a1"]');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/licensing/admin/keys/a1/revoke', { reason: 'refunded' }]]);
    expect(card(el, 'a1').dataset.state).toBe('revoked');
    expect(q(el, ':scope > section > [role=status], section > [role=status]').textContent).toMatch(/is revoked/);
  });

  it('a cancelled passkey changes nothing and says so', async () => {
    const { el, s } = await mount({}, false);
    await act(el, 'revoke', '[data-licence="a1"]');
    await act(el, 'confirm', '[data-licence="a1"]');
    expect(posts(s).length).toBe(1);
    expect(q(el, '.err').textContent).toMatch(/cancelled/);
    expect(card(el, 'a1').dataset.state).toBe('active');
  });

  it('shows and hides the devices of a key', async () => {
    const { el } = await mount();
    await act(el, 'devices', '[data-licence="a1"]');
    expect(card(el, 'a1').querySelector('[data-devices]').textContent).toMatch(/device-a in use/);
    await act(el, 'devices', '[data-licence="a1"]');
    expect(card(el, 'a1').querySelector('[data-devices]')).toBeNull();
    await act(el, 'devices', '[data-licence="b2"]');
    expect(card(el, 'b2').textContent).toMatch(/No device has used/);
  });

  it('empty, denied and failed states; retry loads again', async () => {
    const empty = await mount({ keys: [] });
    expect(q(empty.el, '[data-empty]')).not.toBeNull();
    const denied = await mount({ status: 403 });
    expect(q(denied.el, '[data-mode="denied"]')).not.toBeNull();
    const failed = await mount({ status: 500 });
    failed.s.status = 200;
    await act(failed.el, 'retry');
    await wait();
    expect(card(failed.el, 'a1')).not.toBeNull();
  });
});
