import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, posts, q, qa, type } from './helpers.js';

afterEach(() => cleanup());
const ids = (el) => qa(el, '[data-order]').map((r) => r.dataset.order);

describe('li-commerce-counter', () => {
  it('lists orders from fixture JSON, newest first, money from cents, titles as text', async () => {
    const { el } = await mount('li-commerce-counter');
    expect(ids(el)).toEqual(['01F', '01E', '01D', '01C', '01B']);
    const e = q(el, '[data-order="01E"]');
    expect(e.querySelector('.total').textContent).toBe('$1,234.05');
    expect(e.textContent).toContain('Nocturne <b>lamp</b>');
    expect(e.querySelector('b')).toBeNull();
    expect(q(el, '[data-today]').textContent).toMatch(/2 orders today, \$1,259\.05/);
  });

  it('take payment confirms first, then posts act with the CSRF header', async () => {
    const { el, s } = await mount('li-commerce-counter');
    await act(el, '[data-order="01F"]', 'pay');
    expect(posts(s)).toEqual([]);
    await act(el, '[data-order="01F"]', 'confirm');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/commerce/admin/orders/01F/act', { action: 'pay' }]]);
    expect(posts(s)[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[role=status]').textContent).toBe('Payment recorded.');
  });

  it('history loads the event trail; a refused act explains inline', async () => {
    const { el } = await mount('li-commerce-counter', { post: 409 });
    await act(el, '[data-order="01E"]', 'details');
    expect(q(el, '[data-order="01E"] .events').textContent).toMatch(/state: draft → placed/);
    await act(el, '[data-order="01E"]', 'cancel');
    await act(el, '[data-order="01E"]', 'confirm');
    expect(q(el, '[data-order="01E"] .err').textContent).toMatch(/moved on/);
  });

  it('403 shows No access', async () => {
    const { el } = await mount('li-commerce-counter', { status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toMatch(/No access/);
  });
});

describe('li-commerce-fulfilment', () => {
  it('queues paid then fulfilling; tracking needs a number, then posts it', async () => {
    const { el, s } = await mount('li-commerce-fulfilment');
    expect(ids(el)).toEqual(['01E', '01D']);
    expect(qa(el, '[data-order="01D"] li-button').map((b) => b.dataset.act)).toEqual(['tracking', 'complete']);
    await act(el, '[data-order="01D"]', 'tracking');
    await act(el, '[data-order="01D"]', 'confirm');
    expect(posts(s)).toEqual([]);
    await type(el, 'text', 'TRK-NOC-1', '[data-order="01D"]');
    await act(el, '[data-order="01D"]', 'confirm');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/commerce/admin/orders/01D/fulfil', { step: 'tracking', text: 'TRK-NOC-1' }]]);
  });

  it('empty queue says so', async () => {
    const { el } = await mount('li-commerce-fulfilment', { orders: [] });
    expect(q(el, '[data-state="empty"]').textContent).toMatch(/Nothing to pick/);
  });
});

describe('li-commerce-catalog', () => {
  it('receive stock checks the quantity, then posts receive + reason', async () => {
    const { el, s } = await mount('li-commerce-catalog');
    expect(q(el, '[data-variant="V1"]').textContent).toMatch(/NOC-MUG.*\$25\.00/);
    await act(el, '[data-variant="V1"]', 'receive');
    await type(el, 'qty', '1.5', '[data-variant="V1"]');
    await type(el, 'text', 'delivery', '[data-variant="V1"]');
    await act(el, '[data-variant="V1"]', 'confirm');
    expect(posts(s)).toEqual([]);
    await type(el, 'qty', '12', '[data-variant="V1"]');
    await act(el, '[data-variant="V1"]', 'confirm');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/commerce/admin/variants/V1/stock', { receive: 12, reason: 'delivery' }]]);
  });
});
