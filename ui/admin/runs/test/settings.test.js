// Trip defaults (A1-04): the eight settings in the stored keys (hold_minutes, offer_hours, not
// ms), bad values never write, unsaved edits are named and can be discarded, only changed keys
// are written, and the saved values come back after a reload. No booking switch, no policy version.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, wait } from './helpers.js';
import { CFG } from './mock.js';
import { checkSettings, toForm, unsaved } from '../src/settings_api.js';

afterEach(() => cleanup());
const writes = (s) => s.calls.filter((c) => c.method !== 'GET');
const field = (el, f) => q(el, `[data-settings] li-input[data-field=${f}]`);
const set = (el, f, v) => pick(field(el, f), v);
const loaded = (el) => vi.waitFor(() => { if (!field(el, 'seats')) throw new Error('settings not loaded'); });
async function view(el) {
  await pick(q(el, 'li-segmented[data-field=view]'), 'settings');
  await loaded(el);
  await wait();
}
const CFG_MS = { ...CFG, hold_ms: 15 * 60000, offer_ms: 12 * 3600000 };

describe('settings client', () => {
  it('reads ms as minutes/hours and writes the stored keys, all eight', () => {
    const f = toForm(CFG_MS);
    expect(f).toEqual({ seats: '10', price: '120', hold: '15', offer: '12', hours: '4', sibling: true, sibling_pct: '10', refund: '100' });
    expect(checkSettings({ ...f, price: '99.50', hours: '4.5' }).body).toEqual({ seats: '10', list_cents: '9950', hold_minutes: '15', offer_hours: '12', block_minutes: '270', sibling_on: 'true', sibling_pct: '10', operator_refund_pct: '100' });
    expect(Object.keys(checkSettings(f).body)).not.toContain('booking_enabled');
    expect(Object.keys(checkSettings(f).body)).not.toContain('policy_version');
  });
  it('refuses bad values with words', () => {
    const e = checkSettings({ seats: '0', price: 'ten', hold: '-1', offer: '200', hours: '4.1', sibling: false, sibling_pct: '101', refund: '1.5' }).err;
    expect(Object.keys(e).sort()).toEqual(['hold', 'hours', 'offer', 'price', 'refund', 'seats', 'sibling_pct']);
    expect(unsaved({ ...toForm(CFG_MS), seats: ' 10 ' }, toForm(CFG_MS))).toEqual([]);
  });
});

describe('li-admin-runs settings view', () => {
  it('shows the stored values, Save off until a change, links Readiness, no booking switch', async () => {
    const { el } = await mount();
    await view(el);
    expect(field(el, 'hold').value).toBe('15');
    expect(field(el, 'hours').value).toBe('4');
    expect(q(el, 'li-button[data-act=save-settings]').disabled).toBe(true);
    expect(q(el, '[data-settings] a[data-act=readiness]').getAttribute('href')).toBe('#/p/readiness');
    expect(q(el, '[data-settings] [data-field=booking_enabled]')).toBe(null);
    expect(q(el, '[data-settings]').textContent).toMatch(/never changes a seat already booked/);
  });
  it('a bad value never writes; unsaved edits are named, then discarded', async () => {
    const { el, s } = await mount();
    await view(el);
    await set(el, 'seats', '0');
    await set(el, 'hold', '30');
    expect(q(el, '[data-unsaved]').textContent).toBe('Unsaved: seats, hold.');
    await act(el, 'save-settings');
    expect(field(el, 'seats').error).toBe('Seats is a whole number from 1 to 200.');
    expect(writes(s)).toEqual([]);
    await act(el, 'discard');
    expect(q(el, '[data-unsaved]')).toBe(null);
    expect(field(el, 'hold').value).toBe('15');
  });
  it('saves only the changed keys and they survive a reload', async () => {
    const { el, s } = await mount();
    await view(el);
    await set(el, 'price', '95');
    await set(el, 'hold', '20');
    await set(el, 'offer', '6');
    await set(el, 'hours', '3.5');
    await set(el, 'sibling_pct', '15');
    await set(el, 'refund', '50');
    await set(el, 'seats', '12');
    q(el, '[data-settings] li-switch[data-field=sibling]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: false } }));
    await wait();
    await act(el, 'save-settings');
    await vi.waitFor(() => { if (!q(el, '[data-settings] [role=status]')) throw new Error('not saved yet'); });
    expect(writes(s).map((w) => [w.path.split('/').pop(), w.body.value])).toEqual([
      ['seats', '12'], ['list_cents', '9500'], ['hold_minutes', '20'], ['offer_hours', '6'], ['block_minutes', '210'], ['sibling_on', 'false'], ['sibling_pct', '15'], ['operator_refund_pct', '50'],
    ]);
    expect(q(el, '[data-settings] [role=status]').textContent).toBe('Saved 8 settings. New trips use them; booked seats keep their price.');
    cleanup();
    const again = await mount();
    again.s.cfg = s.cfg;
    await view(again.el);
    expect(['seats', 'price', 'hold', 'offer', 'hours', 'sibling_pct', 'refund'].map((f) => field(again.el, f).value)).toEqual(['12', '95', '20', '6', '3.5', '15', '50']);
  });
});
