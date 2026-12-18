// Prices (A1-08): promos, coupons and add-ons listed with on/off (off writes one PUT and the list
// follows the server); a new coupon's code shows once and is never in the list; bad values never
// write. The Cancel policy view mounts li-runs-policy with the plugin's policy.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa, wait } from './helpers.js';
import { checkNew, worth } from '../src/prices_api.js';

afterEach(() => cleanup());
const writes = (s) => s.calls.filter((c) => c.method !== 'GET');
async function view(el, v = 'prices') {
  await pick(q(el, 'li-segmented[data-field=view]'), v);
  await vi.waitFor(() => { if (!q(el, v === 'prices' ? '[data-prices] ul' : 'li-runs-policy')) throw new Error('not loaded'); });
  await wait();
}

describe('prices client', () => {
  it('words a rule and checks a new one', () => {
    expect([worth('fixed', 10000), worth('off', 2050), worth('pct', 15)]).toEqual(['$100', '$20.50 off', '15% off']);
    expect(checkNew('promos', { name: 'Spring', kind: 'pct', value: '15' }).body).toEqual({ name: 'Spring', kind: 'pct', value: 15 });
    expect(checkNew('coupons', { code: 'SPRING-26', kind: 'off', value: '5', max: '3', stacks: true }).body).toEqual({ kind: 'off', value: 500, code: 'SPRING-26', stacks: true, max_uses: 3 });
    expect(checkNew('addons', { name: 'Snack', value: '2.5', max: '' }).body).toEqual({ name: 'Snack', mode: 'flat', cents: 250, zones: [], cap: null });
    expect(Object.keys(checkNew('coupons', { code: 'a b', kind: 'pct', value: '200', max: 'x' }).err).sort()).toEqual(['code', 'max', 'value']);
    expect(checkNew('promos', { name: '', kind: 'off', value: '' }).err).toHaveProperty('name');
  });
});

describe('li-admin-runs prices view', () => {
  it('lists each rule with its switch; never a coupon code', async () => {
    const { el } = await mount();
    await view(el);
    expect(q(el, '[data-list=promos] li').textContent).toMatch(/Launch special.*\$100, every trip, always/s);
    expect(q(el, '[data-list=coupons] li').textContent).toMatch(/10% off, no use limit, adds to the sibling discount/);
    expect(q(el, '[data-list=addons] li').textContent).toMatch(/Snack.*A \$2, B \$3, up to 4 a trip/s);
    expect(qa(el, '[data-prices] li-switch[data-act=toggle]').map((x) => x.checked)).toEqual([true, false, true]);
  });
  it('switching a promo off is one PUT and the list follows the server', async () => {
    const { el, s } = await mount();
    await view(el);
    q(el, '[data-list=promos] li-switch').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: false } }));
    await vi.waitFor(() => { if (!q(el, '[data-note]')) throw new Error('no note'); });
    expect(writes(s).map((c) => [c.method, c.path, c.body])).toEqual([['PUT', '/p/runs/api/admin/promos/seed-launch/active', { on: false }]]);
    expect(q(el, '[data-note]').textContent).toBe('Launch special is off.');
    expect(s.prices.s.p.promos[0].active).toBe(false);
  });
  it('a new coupon shows its code once; a bad one never writes', async () => {
    const { el, s } = await mount();
    await view(el);
    await pick(q(el, '[data-add] li-segmented[data-field=what]'), 'coupons');
    await pick(q(el, '[data-add] li-input[data-field=code]'), 'no');
    await act(el, 'add', '[data-add]');
    expect(writes(s)).toEqual([]);
    expect(q(el, '[data-add] li-input[data-field=code]').error).toMatch(/4 or more/);
    await pick(q(el, '[data-add] li-input[data-field=code]'), 'SPRING-26');
    await pick(q(el, '[data-add] li-input[data-field=value]'), '5');
    await act(el, 'add', '[data-add]');
    await vi.waitFor(() => { if (!q(el, '[data-code]')) throw new Error('no code'); });
    expect(writes(s).map((c) => [c.path, c.body.code, c.body.value])).toEqual([['/p/runs/api/admin/coupons', 'SPRING-26', 500]]);
    expect(q(el, '[data-code]').textContent).toMatch(/SPRING-26.*not shown again/);
    expect(q(el, '[data-list=coupons]').textContent).not.toMatch(/SPRING/);
  });
  it('Cancel policy mounts li-runs-policy over the plugin policy', async () => {
    const { el } = await mount();
    await view(el, 'policy');
    const p = q(el, 'li-runs-policy');
    await vi.waitFor(() => { if (!p.shadowRoot?.querySelector('[data-versions]')) throw new Error('policy not loaded'); });
    expect(p.shadowRoot.querySelector('[data-live]')).not.toBe(null);
  });
});
